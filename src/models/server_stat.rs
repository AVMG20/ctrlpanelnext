use laravel::model::model;
use laravel::time::Timestamp;

/// One minute of a server's resource use: averages, plus the peaks so a short spike (a restart, a
/// burst Docker allowed over the limit) still shows. Kept for two weeks.
#[model]
pub struct ServerStat {
    pub id: u64,
    pub server_id: u64,
    /// The start of the minute.
    pub recorded_at: Timestamp,
    /// 100 is one full core, like the server's `cpu_percent` limit.
    pub cpu_percent: f64,
    pub cpu_percent_max: f64,
    pub memory_bytes: i64,
    pub memory_bytes_max: i64,
    pub disk_bytes: i64,
    /// Bytes per second.
    pub network_rx_bytes: i64,
    pub network_tx_bytes: i64,
}
