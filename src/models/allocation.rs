use std::net::{IpAddr, Ipv4Addr};

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::Server;

/// A host port. Unassigned allocations are the pool new servers draw from.
#[model]
pub struct Allocation {
    pub id: u64,
    pub ip: IpAddr,
    pub port: u16,
    pub server_id: Option<u64>,
    #[default]
    pub is_primary: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub server: BelongsTo<Option<Server>>,
}

#[factory(Allocation)]
pub struct AllocationFactory;

impl AllocationFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Allocation> {
        create!(Allocation {
            ip: IpAddr::V4(Ipv4Addr::LOCALHOST),
            port: fake.unique().number(20_000..=29_999) as u16,
        })
    }
}
