//! A failure on an empty tool pool is planned again only for work that was still waiting.
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use crate::agent::{Agent, AgentContext, AgentFactory};
use crate::board::{Blackboard, TaskResult};
use crate::bus::EventBus;
use crate::graph::{AgentKind, ModelTier, TaskGraph, TaskId, TaskSpec};
use crate::planner::{PlanError, Planner};
use crate::sched::Scheduler;

fn spec(id: u64, deps: &[u64]) -> TaskSpec {
    TaskSpec {
        id: TaskId(id),
        title: format!("t{id}"),
        agent: AgentKind::Api { system: None },
        model: ModelTier::Standard,
        deps: deps.iter().map(|d| TaskId(*d)).collect(),
        prompt: String::new(),
        specialty: String::new(),
        expertise: String::new(),
    }
}

/// Draws rounds until `leaves` are left in the run's pool, then fails.
struct Drains(u32);

impl AgentFactory for Drains {
    fn make(&self, _: &AgentKind) -> Box<dyn Agent> {
        Box::new(Drains(self.0))
    }
}

impl Agent for Drains {
    fn run(&self, ctx: AgentContext) -> Pin<Box<dyn Future<Output = TaskResult> + Send>> {
        while ctx.budget.left() > self.0 && ctx.budget.take(0).is_some() {}
        let task = ctx.task.id;
        Box::pin(async move {
            TaskResult {
                task,
                output: "refused".into(),
                success: false,
            }
        })
    }
}

/// Counts its calls, and plans nothing.
struct Counts(Arc<AtomicUsize>);

impl Planner for Counts {
    fn plan(&self, _: &str) -> Pin<Box<dyn Future<Output = Result<TaskGraph, PlanError>> + Send>> {
        self.0.fetch_add(1, Ordering::Relaxed);
        Box::pin(async { Err(PlanError::Parse("no".into())) })
    }
}

/// Re-plans made for a run of `tasks` whose agents leave `left` rounds in the pool and fail.
async fn replans(tasks: Vec<TaskSpec>, left: u32) -> usize {
    let asked = Arc::new(AtomicUsize::new(0));
    let graph = TaskGraph::new(tasks).unwrap();
    let factory = Arc::new(Drains(left));
    Scheduler::new(graph, Blackboard::new(), EventBus::new(64), factory, 1)
        .with_replan("the goal", Arc::new(Counts(Arc::clone(&asked))))
        .run()
        .await;
    asked.load(Ordering::Relaxed)
}

#[tokio::test]
async fn an_empty_pool_with_nothing_waiting_plans_nothing_again() {
    assert_eq!(replans(vec![spec(0, &[])], 0).await, 0);
    assert_eq!(replans(vec![spec(0, &[])], 1).await, 1, "a round is left");
}

#[tokio::test]
async fn an_empty_pool_still_plans_the_work_that_was_waiting() {
    assert_eq!(replans(vec![spec(0, &[]), spec(1, &[0])], 0).await, 1);
}
