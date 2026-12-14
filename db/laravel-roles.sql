-- See ADR 0020.
DO $$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'padb_app') THEN
        CREATE ROLE padb_app LOGIN PASSWORD 'padb' CREATEDB;
    END IF;
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'padb_read') THEN
        CREATE ROLE padb_read LOGIN PASSWORD 'padb';
    END IF;

    EXECUTE format('ALTER DATABASE %I OWNER TO padb_app', current_database());
    EXECUTE format('REVOKE ALL ON DATABASE %I FROM PUBLIC', current_database());
    EXECUTE format('GRANT CONNECT ON DATABASE %I TO padb_read', current_database());
    ALTER SCHEMA public OWNER TO padb_app;
    REVOKE ALL ON SCHEMA public FROM PUBLIC;
END
$$;
