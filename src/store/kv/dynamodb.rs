// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! DynamoDB: one table `<prefix>_kv` with the collection as partition key and the record key as
//! sort key. Credentials come from the AWS default chain only; the broker stores none.

use std::{collections::HashMap, time::Duration};

use aws_sdk_dynamodb::{
    Client, Config,
    error::{ProvideErrorMetadata, SdkError},
    primitives::Blob,
    types::{
        AttributeDefinition, AttributeValue, BillingMode, KeySchemaElement, KeyType,
        ScalarAttributeType, TableStatus,
    },
};

use super::{Item, KvBackend};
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
             GetItem, PutItem, DeleteItem and Query"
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

impl DynamoBackend {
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
        let invalid = |error: aws_sdk_dynamodb::error::BuildError| {
            StoreError::Backend(format!("DynamoDB: {error}"))
        };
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
                .attribute_definitions(attribute("c").map_err(invalid)?)
                .attribute_definitions(attribute("k").map_err(invalid)?)
                .key_schema(key("c", KeyType::Hash).map_err(invalid)?)
                .key_schema(key("k", KeyType::Range).map_err(invalid)?)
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
            Err(error) if error.code() == Some("ConditionalCheckFailedException") => Ok(false),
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
            Err(error) if error.code() == Some("ConditionalCheckFailedException") => Ok(false),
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
}
