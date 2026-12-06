// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! DynamoDB: one table `<prefix>_kv` with the collection as partition key and the record key as
//! sort key. Credentials come from the AWS default chain only; the broker stores none.

use std::{collections::HashMap, time::Duration};

use aws_sdk_dynamodb::{
    Client, Config,
    error::{ProvideErrorMetadata, SdkError},
    operation::transact_write_items::TransactWriteItemsError,
    primitives::Blob,
    types::{
        AttributeDefinition, AttributeValue, BillingMode, ConditionCheck, Delete, KeySchemaElement,
        KeyType, Put, ScalarAttributeType, TableStatus, TransactWriteItem,
    },
};

use super::{Action, Item, KvBackend, Op, PAGE};
use crate::store::{Result, StoreError};

/// Records in a DynamoDB table.
#[derive(Debug, Clone)]
pub struct DynamoBackend {
    client: Client,
    table: String,
}

fn failure<E, R>(error: &SdkError<E, R>) -> StoreError
where
    E: ProvideErrorMetadata,
{
    // The code names the problem and never holds a credential.
    let text = match error.code() {
        Some("AccessDeniedException") => {
            "the AWS account has no permission: it needs dynamodb:DescribeTable, CreateTable, \
             GetItem, PutItem, DeleteItem, ConditionCheckItem and Query"
                .to_owned()
        }
        Some(code) => format!("DynamoDB: {code}"),
        None => "DynamoDB cannot be reached, or no AWS credentials are available (environment, \
                 profile, or the role of the machine)"
            .to_owned(),
    };
    StoreError::Backend(text)
}

fn text(value: &str) -> AttributeValue {
    AttributeValue::S(value.to_owned())
}

fn item(attributes: &HashMap<String, AttributeValue>) -> Option<Item> {
    let value = attributes.get("v")?.as_b().ok()?.as_ref().to_vec();
    let version = attributes.get("n")?.as_n().ok()?.parse().ok()?;
    Some(Item { value, version })
}

fn record(
    collection: &str,
    key: &str,
    value: Vec<u8>,
    version: u64,
) -> HashMap<String, AttributeValue> {
    HashMap::from([
        ("c".to_owned(), text(collection)),
        ("k".to_owned(), text(key)),
        ("v".to_owned(), AttributeValue::B(Blob::new(value))),
        ("n".to_owned(), AttributeValue::N(version.to_string())),
    ])
}

fn built(error: aws_sdk_dynamodb::error::BuildError) -> StoreError {
    StoreError::Backend(format!("DynamoDB: {error}"))
}

/// The condition of a version: expression, names and values.
fn at_version(
    version: u64,
) -> (
    &'static str,
    HashMap<String, String>,
    HashMap<String, AttributeValue>,
) {
    (
        "#n = :n",
        HashMap::from([("#n".to_owned(), "n".to_owned())]),
        HashMap::from([(":n".to_owned(), AttributeValue::N(version.to_string()))]),
    )
}

impl DynamoBackend {
    fn step(&self, op: Op) -> Result<TransactWriteItem> {
        let key = HashMap::from([
            ("c".to_owned(), text(&op.collection)),
            ("k".to_owned(), text(&op.key)),
        ]);
        let put = |value, version| {
            Put::builder().table_name(&self.table).set_item(Some(record(
                &op.collection,
                &op.key,
                value,
                version,
            )))
        };
        let delete = || {
            Delete::builder()
                .table_name(&self.table)
                .set_key(Some(key.clone()))
        };
        let step = TransactWriteItem::builder();
        Ok(match op.action {
            Action::Check(at) => {
                let (condition, names, values) = at_version(at);
                let check = ConditionCheck::builder()
                    .table_name(&self.table)
                    .set_key(Some(key.clone()))
                    .condition_expression(condition)
                    .set_expression_attribute_names(Some(names))
                    .set_expression_attribute_values(Some(values));
                step.condition_check(check.build().map_err(built)?)
            }
            Action::Create(value) => step.put(
                put(value, 1)
                    .condition_expression("attribute_not_exists(#c)")
                    .expression_attribute_names("#c", "c")
                    .build()
                    .map_err(built)?,
            ),
            Action::Replace(at, value) => {
                let (condition, names, values) = at_version(at);
                step.put(
                    put(value, at + 1)
                        .condition_expression(condition)
                        .set_expression_attribute_names(Some(names))
                        .set_expression_attribute_values(Some(values))
                        .build()
                        .map_err(built)?,
                )
            }
            Action::Put(value) => step.put(put(value, 1).build().map_err(built)?),
            Action::Delete => step.delete(delete().build().map_err(built)?),
            Action::DeleteAt(at) => {
                let (condition, names, values) = at_version(at);
                step.delete(
                    delete()
                        .condition_expression(condition)
                        .set_expression_attribute_names(Some(names))
                        .set_expression_attribute_values(Some(values))
                        .build()
                        .map_err(built)?,
                )
            }
        }
        .build())
    }

    /// The client configuration of the AWS default chain for a region and, for DynamoDB Local,
    /// an endpoint.
    pub async fn default_config(region: &str, endpoint: Option<&str>) -> Config {
        let mut loader = aws_config::defaults(aws_config::BehaviorVersion::latest())
            .region(aws_config::Region::new(region.to_owned()));
        if let Some(endpoint) = endpoint {
            loader = loader.endpoint_url(endpoint);
        }
        Config::from(&loader.load().await)
    }

    /// Uses the table of the prefix, creating it when it is missing.
    pub async fn connect(config: Config, prefix: &str) -> Result<Self> {
        let backend = Self {
            client: Client::from_conf(config),
            table: format!("{prefix}_kv"),
        };
        backend.ensure_table().await?;
        Ok(backend)
    }

    async fn status(&self) -> Result<Option<TableStatus>> {
        match self
            .client
            .describe_table()
            .table_name(&self.table)
            .send()
            .await
        {
            Ok(found) => Ok(found.table.and_then(|table| table.table_status)),
            Err(error) if error.code() == Some("ResourceNotFoundException") => Ok(None),
            Err(error) => Err(failure(&error)),
        }
    }

    async fn ensure_table(&self) -> Result<()> {
        if self.status().await?.is_none() {
            let attribute = |name: &str| {
                AttributeDefinition::builder()
                    .attribute_name(name)
                    .attribute_type(ScalarAttributeType::S)
                    .build()
            };
            let key = |name: &str, kind| {
                KeySchemaElement::builder()
                    .attribute_name(name)
                    .key_type(kind)
                    .build()
            };
            let created = self
                .client
                .create_table()
                .table_name(&self.table)
                .attribute_definitions(attribute("c").map_err(built)?)
                .attribute_definitions(attribute("k").map_err(built)?)
                .key_schema(key("c", KeyType::Hash).map_err(built)?)
                .key_schema(key("k", KeyType::Range).map_err(built)?)
                .billing_mode(BillingMode::PayPerRequest)
                .send()
                .await;
            match created {
                Ok(_) => {}
                // Another instance created it meanwhile.
                Err(error) if error.code() == Some("ResourceInUseException") => {}
                Err(error) => return Err(failure(&error)),
            }
        }
        for _ in 0..120 {
            if self.status().await? == Some(TableStatus::Active) {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        Err(StoreError::Backend(
            "the DynamoDB table did not become active in time".into(),
        ))
    }
}

impl KvBackend for DynamoBackend {
    async fn get(&self, collection: &str, key: &str) -> Result<Option<Item>> {
        let found = self
            .client
            .get_item()
            .table_name(&self.table)
            .key("c", text(collection))
            .key("k", text(key))
            .consistent_read(true)
            .send()
            .await
            .map_err(|error| failure(&error))?;
        Ok(found.item.as_ref().and_then(item))
    }

    async fn put(&self, collection: &str, key: &str, value: Vec<u8>) -> Result<()> {
        self.client
            .put_item()
            .table_name(&self.table)
            .set_item(Some(record(collection, key, value, 1)))
            .send()
            .await
            .map_err(|error| failure(&error))?;
        Ok(())
    }

    async fn create(&self, collection: &str, key: &str, value: Vec<u8>) -> Result<bool> {
        let done = self
            .client
            .put_item()
            .table_name(&self.table)
            .set_item(Some(record(collection, key, value, 1)))
            .condition_expression("attribute_not_exists(#c)")
            .expression_attribute_names("#c", "c")
            .send()
            .await;
        match done {
            Ok(_) => Ok(true),
            Err(error)
                if matches!(
                    error.code(),
                    Some("ConditionalCheckFailedException" | "TransactionConflictException")
                ) =>
            {
                Ok(false)
            }
            Err(error) => Err(failure(&error)),
        }
    }

    async fn replace(
        &self,
        collection: &str,
        key: &str,
        expected: u64,
        value: Vec<u8>,
    ) -> Result<bool> {
        let done = self
            .client
            .put_item()
            .table_name(&self.table)
            .set_item(Some(record(collection, key, value, expected + 1)))
            .condition_expression("#n = :n")
            .expression_attribute_names("#n", "n")
            .expression_attribute_values(":n", AttributeValue::N(expected.to_string()))
            .send()
            .await;
        match done {
            Ok(_) => Ok(true),
            Err(error)
                if matches!(
                    error.code(),
                    Some("ConditionalCheckFailedException" | "TransactionConflictException")
                ) =>
            {
                Ok(false)
            }
            Err(error) => Err(failure(&error)),
        }
    }

    async fn delete(&self, collection: &str, key: &str) -> Result<()> {
        self.client
            .delete_item()
            .table_name(&self.table)
            .key("c", text(collection))
            .key("k", text(key))
            .send()
            .await
            .map_err(|error| failure(&error))?;
        Ok(())
    }

    async fn list(&self, collection: &str) -> Result<Vec<(String, Vec<u8>)>> {
        let mut pages = self
            .client
            .query()
            .table_name(&self.table)
            .key_condition_expression("#c = :c")
            .expression_attribute_names("#c", "c")
            .expression_attribute_values(":c", text(collection))
            .consistent_read(true)
            .limit(PAGE.into())
            .into_paginator()
            .send();
        let mut found = Vec::new();
        while let Some(page) = pages.next().await {
            let page = page.map_err(|error| failure(&error))?;
            for attributes in page.items() {
                let key = attributes.get("k").and_then(|k| k.as_s().ok());
                if let Some((key, item)) = key.zip(item(attributes)) {
                    found.push((key.clone(), item.value));
                }
            }
        }
        Ok(found)
    }

    async fn keys(&self, collection: &str) -> Result<Vec<String>> {
        let mut pages = self
            .client
            .query()
            .table_name(&self.table)
            .key_condition_expression("#c = :c")
            .projection_expression("#k")
            .expression_attribute_names("#c", "c")
            .expression_attribute_names("#k", "k")
            .expression_attribute_values(":c", text(collection))
            .consistent_read(true)
            .limit(PAGE.into())
            .into_paginator()
            .send();
        let mut found = Vec::new();
        while let Some(page) = pages.next().await {
            let page = page.map_err(|error| failure(&error))?;
            found.extend(
                page.items()
                    .iter()
                    .filter_map(|item| item.get("k")?.as_s().ok().cloned()),
            );
        }
        Ok(found)
    }

    async fn transact(&self, ops: Vec<Op>) -> Result<bool> {
        let steps = ops
            .into_iter()
            .map(|op| self.step(op))
            .collect::<Result<Vec<_>>>()?;
        let done = self
            .client
            .transact_write_items()
            .set_transact_items(Some(steps))
            .send()
            .await;
        let Err(error) = done else { return Ok(true) };
        // Cancelled by a condition or by another transaction: the caller reads again. Any
        // other reason (throttling, size) is an error.
        let retry = match error.as_service_error() {
            Some(TransactWriteItemsError::TransactionCanceledException(cancelled)) => {
                cancelled.cancellation_reasons().iter().all(|reason| {
                    matches!(
                        reason.code(),
                        None | Some("None" | "ConditionalCheckFailed" | "TransactionConflict")
                    )
                })
            }
            Some(TransactWriteItemsError::TransactionInProgressException(_)) => true,
            _ => false,
        };
        if retry {
            Ok(false)
        } else {
            Err(failure(&error))
        }
    }
}
