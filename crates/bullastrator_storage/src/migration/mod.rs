pub struct Migration {
    pub version: &'static str,
    pub sql: &'static str,
}

pub const MIGRATION_TABLE: Migration = Migration {
    version: "m2026_10_20_01_migration_table",
    sql: include_str!("m2026_10_20_01_migration_table.sql"),
};

pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: "m2026_10_04_01_init",
        sql: include_str!("m2026_10_04_01_init.sql"),
    },
    Migration {
        version: "m2026_10_20_02_add_sort_order",
        sql: include_str!("m2026_10_20_02_add_sort_order.sql"),
    },
    Migration {
        version: "m2026_11_08_01_add_user_roles",
        sql: include_str!("m2026_11_08_01_add_user_roles.sql"),
    },
    Migration {
        version: "m2026_11_16_01_add_connection_resource_scopes",
        sql: include_str!("m2026_11_16_01_add_connection_resource_scopes.sql"),
    },
    Migration {
        version: "m2026_12_06_01_simplify_roles",
        sql: include_str!("m2026_12_06_01_simplify_roles.sql"),
    },
    Migration {
        version: "m2026_12_06_02_workspace_member_admin_roles",
        sql: include_str!("m2026_12_06_02_workspace_member_admin_roles.sql"),
    },
    Migration {
        version: "m2026_12_06_03_backfill_global_admin",
        sql: include_str!("m2026_12_06_03_backfill_global_admin.sql"),
    },
    Migration {
        version: "m2026_12_06_04_user_scoped_tabs",
        sql: include_str!("m2026_12_06_04_user_scoped_tabs.sql"),
    },
    Migration {
        version: "m2026_12_12_01_ensure_default_folders",
        sql: include_str!("m2026_12_12_01_ensure_default_folders.sql"),
    },
    Migration {
        version: "m2026_12_20_01_add_audit_logs",
        sql: include_str!("m2026_12_20_01_add_audit_logs.sql"),
    },
    Migration {
        version: "m2026_12_20_02_add_folder_queue_roles",
        sql: include_str!("m2026_12_20_02_add_folder_queue_roles.sql"),
    },
    Migration {
        version: "m2026_12_26_01_add_password_setup_tokens",
        sql: include_str!("m2026_12_26_01_add_password_setup_tokens.sql"),
    },
];
