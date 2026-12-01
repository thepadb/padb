-- Local and CI database roles: the API's and the website's, kept apart. See ADR 0020
-- Plain SQL, run as a superuser on each database any number of times: `just serve` runs it on `padb`, `just test-e2e`
-- on `padb_e2e`, CI on its own, and the API's tests on theirs. Staging does the same by hand once; see the README.
DO $$
DECLARE
    statement text;
BEGIN
    -- The API: owns the public schema and applies its migrations (ADR 0017), and creates the databases tests run in
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'padb_api') THEN
        CREATE ROLE padb_api LOGIN PASSWORD 'padb' CREATEDB;
    END IF;
    -- The website: Better Auth's tables, in the auth schema only
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'padb_website') THEN
        CREATE ROLE padb_website LOGIN PASSWORD 'padb';
    END IF;

    -- The API's: the database and every schema but auth, with anything already in them, e.g. public's tables migrated
    -- as the superuser before these roles existed, or sqlx's test bookkeeping in _sqlx_test
    EXECUTE format('ALTER DATABASE %I OWNER TO padb_api', current_database());
    FOR statement IN
        SELECT format('ALTER SCHEMA %I OWNER TO padb_api', nspname)
        FROM pg_namespace
        WHERE nspname NOT IN ('auth', 'information_schema') AND nspname NOT LIKE 'pg\_%'
            AND pg_get_userbyid(nspowner) <> 'padb_api'
        UNION ALL
        SELECT format('ALTER TABLE %I.%I OWNER TO padb_api', schemaname, tablename)
        FROM pg_tables
        WHERE schemaname NOT IN ('auth', 'information_schema') AND schemaname NOT LIKE 'pg\_%'
            AND tableowner <> 'padb_api'
        UNION ALL
        SELECT format('ALTER SEQUENCE %I.%I OWNER TO padb_api', schemaname, sequencename)
        FROM pg_sequences
        WHERE schemaname NOT IN ('auth', 'information_schema') AND schemaname NOT LIKE 'pg\_%'
            AND sequenceowner <> 'padb_api'
            -- Identity sequences follow their tables
            AND NOT EXISTS (
                SELECT FROM pg_depend d JOIN pg_class c ON c.oid = d.objid
                WHERE c.relname = sequencename AND d.deptype IN ('a', 'i')
            )
        UNION ALL
        SELECT format('ALTER TYPE %I.%I OWNER TO padb_api', n.nspname, t.typname)
        FROM pg_type t JOIN pg_namespace n ON n.oid = t.typnamespace
        WHERE n.nspname = 'public' AND t.typtype IN ('e', 'd') AND pg_get_userbyid(t.typowner) <> 'padb_api'
        UNION ALL
        SELECT format('ALTER FUNCTION %I.%I(%s) OWNER TO padb_api', n.nspname, p.proname, pg_get_function_identity_arguments(p.oid))
        FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace
        WHERE n.nspname IN ('public', '_sqlx_test') AND pg_get_userbyid(p.proowner) <> 'padb_api'
    LOOP
        EXECUTE statement;
    END LOOP;

    -- The website's: only the auth schema, which nobody else may use, the API included
    IF NOT EXISTS (SELECT FROM pg_namespace WHERE nspname = 'auth') THEN
        CREATE SCHEMA auth AUTHORIZATION padb_website;
    END IF;
    ALTER SCHEMA auth OWNER TO padb_website;
    REVOKE ALL ON SCHEMA auth FROM PUBLIC;
    -- Nor may the website look in the API's
    REVOKE ALL ON SCHEMA public FROM PUBLIC;
END
$$;
