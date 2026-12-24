#![allow(unused)]

use std::thread;
use std::time::Duration;
use rocket::serde::json::{from_str, Value};
use rocket::serde::json::serde_json::Map;
use testcontainers::{
    ContainerAsync,
    GenericImage,
    GenericBuildableImage,
    ImageExt,
    core::{
        IntoContainerPort,
        WaitFor,
        ExecCommand,
    },
    runners::{
        AsyncRunner,
        AsyncBuilder,
    },
};
use tokio::io::AsyncReadExt;

pub struct ServerContainer {
    container: ContainerAsync<GenericImage>,
    port: u16,
}

impl ServerContainer {
    pub fn new(container: ContainerAsync<GenericImage>, port: u16) -> Self {
        Self {
            container: container,
            port: port,
        }
    }
}

pub struct SqlServerContainer(ServerContainer);

impl SqlServerContainer {
    pub async fn spawn() -> Self {
        let sql_server = GenericImage::new("besiedlungszug/herald-sql-server", "0.4.1")
            .with_wait_for(WaitFor::message_on_stdout("Ready for connections."))
            .with_exposed_port(3306.tcp())
            .with_env_var("DOLT_ROOT_HOST", "%")
            .start()
            .await
            .unwrap();
        let port = sql_server.get_host_port_ipv4(3306).await.unwrap();
        Self(ServerContainer::new(sql_server, port))
    }

    pub fn url(&self) -> String {
        format!("mysql://root@localhost:{}/herald", self.port())
    }

    pub fn port(&self) -> u16 {
        self.0.port
    }
    
    async fn exec(&self, c: ExecCommand) {
        let mut result = self.0.container.exec(c)
            .await.unwrap();
        assert_eq!(result.exit_code().await.unwrap().unwrap(), 0);
        let mut buf = String::new();
        result.stdout().read_to_string(&mut buf).await;
        result.stderr().read_to_string(&mut buf).await;
        println!("> dolt sql");
        println!("{}", buf);
        println!("<<<");
    }

    pub async fn create_open_event(&self) {
        self.exec(ExecCommand::new(vec!["dolt", "sql", "-q", include_str!("create_open_event.sql")])).await;
    }

    pub async fn create_pseudo_registration(&self) {
        self.exec(ExecCommand::new(vec!["dolt", "sql", "-q", include_str!("create_pseudo_registration.sql")])).await;
    }

    pub async fn create_club_information_stub(&self) {
        self.exec(ExecCommand::new(vec!["dolt", "sql", "-q", include_str!("create_club_information_stub.sql")])).await;
    }

    pub async fn approve_single_registration(&self) {
        self.exec(ExecCommand::new(vec!["dolt", "sql", "-q", include_str!("approve_single_registration.sql")])).await;
    }
}

pub struct RocketServerContainer(ServerContainer);

impl RocketServerContainer {
    pub async fn spawn(db_port: u16) -> Self {
        let rocket = GenericBuildableImage::new("localhost/herald/rocket", "latest")
            .with_dockerfile_string(
                r#"FROM debian:stable-slim
                COPY ./herald /usr/local/bin/
                CMD ["/usr/local/bin/herald"]"#
            )
            .with_file(env!("CARGO_BIN_EXE_herald"), "./herald")
            .build_image()
            .await
            .unwrap()
            .with_exposed_port(8000.tcp())
            .with_wait_for(WaitFor::message_on_stdout("Rocket has launched from http://0.0.0.0:8000"))
            .with_env_var("DATABASE_URL", format!("mysql://root@host.containers.internal:{}/herald", db_port))
            .with_env_var("ROCKET_ADDRESS", "0.0.0.0")
            .start()
            .await
            .unwrap();
        let port = rocket.get_host_port_ipv4(8000).await.unwrap();
        Self(ServerContainer::new(rocket, port))
    }

    pub fn path(&self, path: &str) -> String {
        format!("http://localhost:{}{}", self.port(), path)
    }

    pub fn port(&self) -> u16 {
        self.0.port
    }
}

pub struct TestSuite {
    pub db: SqlServerContainer,
    pub http: RocketServerContainer,
}

impl TestSuite {
    pub async fn spawn() -> Self {
        let db = SqlServerContainer::spawn().await;
        let http = RocketServerContainer::spawn(db.port()).await;
        TestSuite {
            db: db,
            http: http,
        }
    }

    pub async fn get(&self, path: &str) -> Value {
        let response = reqwest::get(self.http.path(path)).await.unwrap();
        assert_eq!(response.status(), reqwest::StatusCode::OK);
        assert_eq!(response.headers().get(reqwest::header::CONTENT_TYPE).unwrap(), "application/json");
        let response_text = response.text().await;
        assert!(response_text.is_ok());
        let response_text = response_text.unwrap();
        let response_payload: Result<Value, _> = from_str(&response_text);
        assert!(response_payload.is_ok());
        let response_payload = response_payload.unwrap();
        assert!(response_payload.is_object());
        let response_object = response_payload.as_object().unwrap();
        assert!(response_object.contains_key("data"));
        response_object.get("data").unwrap().clone()
    }
}
