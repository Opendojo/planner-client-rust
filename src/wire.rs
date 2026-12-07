//! Private JSON:API envelopes and conversions (upstream v1 contract).

use serde::{Deserialize, Serialize};

use crate::error::{Error, Problem};
use crate::model::{PageMeta, Task, TaskAttributes, TaskDraft, TaskId, TaskPage, TaskPatch};

/// The only media type accepted on task payloads (JSON:API 1.1).
pub(crate) const JSONAPI_MEDIA_TYPE: &str = "application/vnd.api+json";
const TASK_TYPE: &str = "tasks";

#[derive(Serialize)]
pub(crate) struct CreateEnvelope<'a> {
    data: CreateData<'a>,
}

#[derive(Serialize)]
struct CreateData<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    attributes: &'a TaskDraft,
}

impl<'a> CreateEnvelope<'a> {
    pub(crate) fn new(draft: &'a TaskDraft) -> Self {
        Self {
            data: CreateData {
                kind: TASK_TYPE,
                attributes: draft,
            },
        }
    }
}

#[derive(Serialize)]
pub(crate) struct PatchEnvelope<'a> {
    data: PatchData<'a>,
}

#[derive(Serialize)]
struct PatchData<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    id: TaskId,
    attributes: &'a TaskPatch,
}

impl<'a> PatchEnvelope<'a> {
    pub(crate) fn new(id: TaskId, patch: &'a TaskPatch) -> Self {
        Self {
            data: PatchData {
                kind: TASK_TYPE,
                id,
                attributes: patch,
            },
        }
    }
}

#[derive(Deserialize)]
pub(crate) struct TaskResource {
    #[serde(rename = "type")]
    kind: String,
    id: TaskId,
    attributes: TaskAttributes,
}

impl TaskResource {
    fn into_task(self) -> Result<Task, Error> {
        if self.kind != TASK_TYPE {
            return Err(Error::Decode(format!(
                "unexpected JSON:API resource type {:?}",
                self.kind
            )));
        }
        Ok(Task::new(self.id, self.attributes))
    }
}

#[derive(Deserialize)]
pub(crate) struct SingleDoc {
    pub(crate) data: TaskResource,
}

impl SingleDoc {
    pub(crate) fn into_task(self) -> Result<Task, Error> {
        self.data.into_task()
    }
}

#[derive(Deserialize)]
pub(crate) struct CollectionDoc {
    data: Vec<TaskResource>,
    meta: PageMeta,
}

impl CollectionDoc {
    pub(crate) fn into_page(self) -> Result<TaskPage, Error> {
        let tasks = self
            .data
            .into_iter()
            .map(TaskResource::into_task)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(TaskPage {
            tasks,
            meta: self.meta,
        })
    }
}

#[derive(Deserialize)]
struct ErrorsDoc {
    errors: Vec<Problem>,
}

/// Extract the first problem member from a JSON:API `errors` body.
pub(crate) fn parse_problem(body: &[u8]) -> Option<Problem> {
    serde_json::from_slice::<ErrorsDoc>(body)
        .ok()
        .and_then(|document| document.errors.into_iter().next())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "019963f0-1e4a-7d6b-8c12-2f5b6b7a9c01";

    fn resource(kind: &str) -> String {
        format!(
            r#"{{"type":"{kind}","id":"{ID}","attributes":{{
                "title":"t","status":"PENDING","substate":"OK","priority":5,
                "version":2,"created_at":"2026-12-01T09:00:00Z",
                "updated_at":"2026-12-01T09:00:00Z"}}}}"#
        )
    }

    #[test]
    fn request_envelopes_use_the_vendor_type() {
        let draft = TaskDraft::new("Write the report");
        let json = serde_json::to_string(&CreateEnvelope::new(&draft)).expect("serialize");
        assert_eq!(
            json,
            r#"{"data":{"type":"tasks","attributes":{"title":"Write the report"}}}"#
        );

        let patch = TaskPatch::new().title("New title");
        let json =
            serde_json::to_string(&PatchEnvelope::new(TaskId::parse(ID).expect("id"), &patch))
                .expect("serialize");
        assert_eq!(
            json,
            format!(
                r#"{{"data":{{"type":"tasks","id":"{ID}","attributes":{{"title":"New title"}}}}}}"#
            )
        );
    }

    #[test]
    fn collection_decodes_to_a_typed_page() {
        let body = format!(
            r#"{{"data":[{}],"meta":{{"total":7,"page":1,"page_size":25}}}}"#,
            resource("tasks")
        );
        let doc: CollectionDoc = serde_json::from_str(&body).expect("deserialize");
        let page = doc.into_page().expect("page");
        assert_eq!(page.tasks.len(), 1);
        assert_eq!(page.meta.total, 7);
        assert_eq!(page.tasks[0].version(), 2);
    }

    #[test]
    fn rejects_wrong_resource_type_and_parses_problems() {
        let body = format!(r#"{{"data":{}}}"#, resource("widgets"));
        let doc: SingleDoc = serde_json::from_str(&body).expect("deserialize");
        assert!(doc.into_task().is_err());

        let problem = parse_problem(
            br#"{"errors":[{"type":"https://planner.example/errors/conflict",
                "title":"Conflict","status":409,"detail":"Illegal status transition",
                "instance":"/api/v1/tasks"}]}"#,
        )
        .expect("problem");
        assert_eq!(problem.status, 409);
        assert!(parse_problem(b"not json").is_none());
    }
}
