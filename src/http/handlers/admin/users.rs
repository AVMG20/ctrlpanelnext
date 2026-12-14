use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::json;

use crate::billing::{self, Credits};
use crate::config::demo::Demo;
use crate::http::handlers::billing::TransactionRow;
use crate::models::{CreditTransaction, Server, ServerStatus, SuspensionReason, User};

#[laravel::query]
#[derive(Serialize)]
pub struct UserFilters {
    #[default]
    #[validate(max_length(100))]
    pub search: String,
}

#[laravel::input(fills = User)]
#[validate(authenticated)]
pub struct EditUser {
    #[validate(required, max_length(255))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email, ignore = route("user")))]
    pub email: String,
    pub is_admin: bool,
}

pub async fn index(Query(filters): Query<UserFilters>) -> laravel::Result<Page> {
    let search = filters.search.trim();
    let users = User::query()
        .filter((!search.is_empty()).then(|| User::name.contains(search) | User::email.contains(search)))
        .with_count(User::servers)
        .order_by(User::created_at.desc())
        .order_by(User::id.desc())
        .paginate(25)
        .await?
        .appends(&filters)
        .map(UserRow::from);

    Ok(inertia::render("Admin/Users/Index", props! { users, filters }))
}

pub async fn show(user: User) -> laravel::Result<Page> {
    let servers = user
        .servers()
        .order_by(Server::created_at.desc())
        .order_by(Server::id.desc())
        .get()
        .await?;
    let monthly = billing::monthly_burn(&user).await?;
    let transactions = user
        .credit_transactions()
        .with(CreditTransaction::server)
        .order_by(CreditTransaction::created_at.desc())
        .order_by(CreditTransaction::id.desc())
        .paginate(15)
        .await?
        .map(TransactionRow::from);

    Ok(inertia::render(
        "Admin/Users/Show",
        props! {
            user => json!({
                "id": user.id,
                "name": user.name,
                "email": user.email,
                "is_admin": user.is_admin,
                "email_verified_at": user.email_verified_at,
                "created_at": user.created_at,
                "balance": user.balance,
                "balance_formatted": user.balance.formatted(),
                "monthly_burn_formatted": monthly.formatted(),
                "runs_out_at": billing::runs_out_at(user.balance, monthly),
            }),
            servers => servers.iter().map(UserServer::from).collect::<Vec<_>>(),
            transactions,
        },
    ))
}

pub async fn update(
    Authenticated(admin): Authenticated<User>,
    mut user: User,
    Valid(input): Valid<EditUser>,
) -> laravel::Result<Redirect> {
    if user.id == admin.id && !input.is_admin {
        invalid!(is_admin => "You can't remove your own admin access.");
    }

    if Demo::protects(&user.email) && (input.email != user.email || input.is_admin != user.is_admin) {
        inertia::flash(
            "warning",
            "The demo accounts keep their email and role, so the demo works for everyone.",
        )?;
        return Ok(Redirect::back());
    }

    update!(user { ..input }).await?;
    inertia::flash("success", format!("{} was updated.", user.name))?;

    Ok(Redirect::back())
}

#[derive(Serialize)]
struct UserRow {
    id: u64,
    name: String,
    email: String,
    is_admin: bool,
    balance: Credits,
    balance_formatted: String,
    servers_count: u64,
    created_at: Timestamp,
}

impl From<User> for UserRow {
    fn from(user: User) -> Self {
        Self {
            id: user.id,
            servers_count: user.servers.count(),
            balance_formatted: user.balance.formatted(),
            balance: user.balance,
            is_admin: user.is_admin,
            created_at: user.created_at,
            name: user.name,
            email: user.email,
        }
    }
}

#[derive(Serialize)]
struct UserServer {
    uuid: String,
    name: String,
    status: ServerStatus,
    suspension_reason: Option<SuspensionReason>,
    monthly_formatted: String,
    paid_until: Option<Timestamp>,
}

impl From<&Server> for UserServer {
    fn from(server: &Server) -> Self {
        Self {
            uuid: server.uuid.to_string(),
            name: server.name.clone(),
            status: server.status,
            suspension_reason: server.suspension_reason,
            monthly_formatted: server.price_per_month.formatted(),
            paid_until: server.billed_until,
        }
    }
}
