// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The database servers of the tests. A container is removed when its guard is dropped, also
//! after a failed assertion.

use std::time::Duration;

use testcontainers_modules::testcontainers::{
    Container, GenericImage, ImageExt, core::ContainerPort, runners::SyncRunner,
};

/// A running server.
pub struct Server {
    pub host: String,
    pub port: u16,
    container: Option<Container<GenericImage>>,
}

impl Drop for Server {
    fn drop(&mut self) {
        if let Some(container) = self.container.take() {
            // The blocking client must not be dropped inside an async runtime.
            if std::thread::spawn(move || drop(container)).join().is_err() {
                eprintln!("a test container could not be removed");
            }
        }
    }
}

pub fn start(image: &str, tag: &str, port: u16, env: &[(&str, &str)]) -> Server {
    start_with(image, tag, port, env, &[], &[])
}

/// The same with files copied into the container before it starts, and its command.
pub fn start_with(
    image: &str,
    tag: &str,
    port: u16,
    env: &[(&str, &str)],
    files: &[(&str, &[u8])],
    command: &[&str],
) -> Server {
    let mut request = GenericImage::new(image, tag)
        .with_exposed_port(ContainerPort::Tcp(port))
        .with_startup_timeout(Duration::from_secs(300));
    for (name, value) in env {
        request = request.with_env_var(*name, *value);
    }
    for (path, content) in files {
        request = request.with_copy_to(*path, content.to_vec());
    }
    if !command.is_empty() {
        request = request.with_cmd(command.iter().copied());
    }
    std::thread::spawn(move || {
        let container = request
            .start()
            .expect("start the container (is Docker running?)");
        let host = container.get_host().expect("container host").to_string();
        let port = container
            .get_host_port_ipv4(ContainerPort::Tcp(port))
            .expect("container port");
        Server {
            // The tests need an address on this machine.
            host: if host == "localhost" {
                "127.0.0.1".into()
            } else {
                host
            },
            port,
            container: Some(container),
        }
    })
    .join()
    .expect("test container")
}
