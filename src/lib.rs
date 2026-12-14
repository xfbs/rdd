use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Requirement,
    Specification,
    Decision,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Draft,
}

#[derive(Serialize, Deserialize)]
pub struct Metadata {
    kind: Kind,
    status: Status,
}

#[derive(Serialize, Deserialize)]
pub struct Spec(u64);

#[derive(Serialize, Deserialize)]
pub struct Rev(Arc<Sha256>);

#[derive(Serialize, Deserialize)]
pub struct Sha256([u8; 32]);

#[derive(Serialize, Deserialize)]
pub struct Dependency {
    spec: Spec,
    revision: Rev,
}
