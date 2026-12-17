// Copyright 2026 OpenObserve Inc.
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program.  If not, see <http://www.gnu.org/licenses/>.

//! Ends every password-style browser session once, since a row a sign-in link made looks the
//! same as a password sign-in's; SSO, root-session and support request rows stay.

use sea_orm::ConnectionTrait;
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        let ended = db
            .execute(db.get_database_backend().build(&delete_statement()))
            .await?
            .rows_affected();
        log::info!("[SESSIONS] ended {ended} password sessions; their users sign in again");
        Ok(())
    }

    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        Ok(())
    }
}

/// `Native ` rows name a password account; `Basic ` rows are pre-`Native` password sessions.
fn delete_statement() -> DeleteStatement {
    Query::delete()
        .from_table(Sessions::Table)
        .cond_where(
            Cond::any()
                .add(Expr::col(Sessions::AccessToken).like("Native %"))
                .add(Expr::col(Sessions::AccessToken).like("Basic %")),
        )
        .to_owned()
}

#[derive(DeriveIden)]
enum Sessions {
    Table,
    AccessToken,
}

#[cfg(test)]
mod tests {
    use sea_orm::{Database, Statement};

    use super::*;

    #[tokio::test]
    async fn password_sessions_end_and_every_other_row_stays() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        db.execute_unprepared(
            "CREATE TABLE sessions (session_id varchar(256) PRIMARY KEY, access_token text, \
             created_at bigint, updated_at bigint, expires_at bigint)",
        )
        .await
        .unwrap();
        db.execute_unprepared(
            "INSERT INTO sessions VALUES \
             ('link', 'Native user@example.com', 1, 1, 9), \
             ('legacy', 'Basic dXNlcjpwYXNz', 1, 1, 9), \
             ('sso', 'eyJhbGciOiJSUzI1NiJ9.e30.sig', 1, 1, 9), \
             ('root', 'Support {\"email\":\"e@x.io\"}', 1, 1, 9), \
             ('sr-000000000000000000000001', 'SupportPending {}', 1, 1, 9)",
        )
        .await
        .unwrap();

        Migration.up(&SchemaManager::new(&db)).await.unwrap();

        let rows = db
            .query_all(Statement::from_string(
                db.get_database_backend(),
                "SELECT session_id FROM sessions ORDER BY session_id",
            ))
            .await
            .unwrap();
        let left: Vec<String> = rows
            .iter()
            .map(|r| r.try_get("", "session_id").unwrap())
            .collect();
        assert_eq!(left, ["root", "sr-000000000000000000000001", "sso"]);
    }
}
