//! The smoke test of the stack: one trivial workflow runs on a worker of this process, and the
//! client reads its result.

mod support;

use temporalio_client::{WorkflowGetResultOptions, WorkflowStartOptions};
use temporalio_macros::{workflow, workflow_methods};
use temporalio_sdk::{Runtime, Worker, WorkerOptions, WorkflowContext, WorkflowResult};

const TASK_QUEUE: &str = "stack-smoke";

#[workflow]
#[derive(Default)]
struct AddOne;

#[workflow_methods]
impl AddOne {
    #[run]
    async fn run(_ctx: &mut WorkflowContext<Self>, value: i64) -> WorkflowResult<i64> {
        Ok(value + 1)
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the stack that ./check.sh starts"]
async fn a_trivial_workflow_completes_with_the_result_the_client_reads() {
    support::bounded(async {
        let client = support::client().await;
        let runtime = Runtime::from_current_tokio(Default::default()).expect("a runtime");
        let options = WorkerOptions::new(TASK_QUEUE)
            .register_workflow::<AddOne>()
            .expect("the workflow registers")
            .build();
        let worker = Worker::new(&runtime, client.clone(), options).expect("a worker");

        let mut result = None;
        worker
            .run_until(async {
                let handle = client
                    .start_workflow(
                        AddOne::run,
                        41,
                        WorkflowStartOptions::new(TASK_QUEUE, "stack-smoke-add-one").build(),
                    )
                    .await
                    .expect("the workflow starts");
                result = Some(
                    handle
                        .get_result(WorkflowGetResultOptions::default())
                        .await
                        .expect("the workflow completes"),
                );
            })
            .await
            .expect("the worker runs and shuts down");

        assert_eq!(result, Some(42));
    })
    .await;
}
