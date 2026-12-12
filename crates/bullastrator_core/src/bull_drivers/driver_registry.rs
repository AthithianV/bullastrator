use std::collections::HashMap;

use anyhow::Result;
use serde_json::Value;

use crate::{
    bull_drivers::bullmq_driver_v5::BullmqV5Driver,
    models::job::{JobOptions, JobStatus},
};

pub type QueueKeysFn = Box<dyn Fn(&str, &str) -> Vec<String> + Send + Sync>;
pub type QueueJobKeysFn = Box<dyn Fn(&str, &str, &str) -> Vec<String> + Send + Sync>;
pub type QueuePauseKeysFn = Box<dyn Fn(&str, &str, bool) -> Vec<String> + Send + Sync>;
pub type RetryArgsFn = Box<dyn Fn(&str, bool) -> Vec<String> + Send + Sync>;
pub type QueueJobKeyFn = Box<dyn Fn(&str, &str, &str) -> String + Send + Sync>;
pub type QueueSearchKeysFn = Box<dyn Fn(&str, &str, JobStatus) -> Vec<String> + Send + Sync>;

pub trait BullmqDriver: Send + Sync {
    fn version(&self) -> &str;

    // --- Queues ---
    fn get_queues(&self) -> &'static str;

    // --- Job Lifecycle ---
    fn add(&self) -> (&'static str, QueueKeysFn);
    fn add_job_args(
        &self,
        prefix: &str,
        queue_name: &str,
        job_name: &str,
        data: &Value,
        opts: &JobOptions,
    ) -> Result<Vec<Vec<u8>>>;
    fn add_delayed(&self) -> (&'static str, QueueKeysFn);
    fn add_prioritized(&self) -> (&'static str, QueueKeysFn);
    fn remove(&self) -> (&'static str, QueueJobKeysFn);
    fn retry(&self) -> (&'static str, QueueJobKeysFn, RetryArgsFn);
    fn reprocess(&self) -> (&'static str, QueueJobKeysFn, RetryArgsFn);
    fn promote(&self) -> (&'static str, QueueKeysFn);

    // --- Queue Management ---
    fn pause(&self) -> (&'static str, QueuePauseKeysFn);
    fn clean(&self) -> (&'static str, QueueJobKeysFn);

    // --- Advanced / Maintenance ---
    fn update(&self) -> (&'static str, QueueJobKeyFn);

    // -- Monitoring --
    fn get_counts(&self) -> &'static str;

    fn search(&self) -> (&'static str, QueueSearchKeysFn);
    fn get(&self) -> (&'static str, QueueJobKeyFn);

    fn get_job_data(&self) -> (&'static str, QueueJobKeyFn);

    fn get_job_logs(&self) -> (&'static str, QueueJobKeysFn);

    // --- State Transitions ---
    // Used for moving jobs manually (e.g., from 'failed' back to 'wait')
    // fn move_to_active(
    //     &self,
    // ) -> (
    //     &'static str,
    //     Box<dyn Fn(&str, &str) -> Vec<String> + Send + Sync>,
    // );
    // fn move_to_completed(
    //     &self,
    // ) -> (
    //     &'static str,
    //     Box<dyn Fn(&str, &str) -> Vec<String> + Send + Sync>,
    // );
    // fn move_to_failed(
    //     &self,
    // ) -> (
    //     &'static str,
    //     Box<dyn Fn(&str, &str) -> Vec<String> + Send + Sync>,
    // );

    // fn move_stalled(
    //     &self,
    // ) -> (
    //     &'static str,
    //     Box<dyn Fn(&str, &str) -> Vec<String> + Send + Sync>,
    // );

    // fn obliterate_queue(
    //     &self,
    // ) -> (
    //     &'static str,
    //     Box<dyn Fn(&str, &str) -> Vec<String> + Send + Sync>,
    // );
}

pub struct DriverRegistry {
    // We store our drivers here
    drivers: HashMap<String, Box<dyn BullmqDriver>>,
}

impl DriverRegistry {
    pub fn new() -> Self {
        let mut drivers: HashMap<String, Box<dyn BullmqDriver>> = HashMap::new();

        // Populate the address book
        drivers.insert("5.x".to_string(), Box::new(BullmqV5Driver));

        Self { drivers }
    }

    pub fn get(&self, version: &str) -> Option<&dyn BullmqDriver> {
        // Find the right driver for the version
        self.drivers.get(version).map(Box::as_ref)
    }
}

impl Default for DriverRegistry {
    fn default() -> Self {
        Self::new()
    }
}
