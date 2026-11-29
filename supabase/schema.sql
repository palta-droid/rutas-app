-- Esquema de sincronización para Supabase.
--
-- Ejecutar en el SQL Editor del proyecto. Cada usuario autenticado guarda un
-- snapshot (texto JSON) por dispositivo. Las políticas RLS impiden que un
-- usuario lea o escriba los datos de otro.

create table if not exists public.snapshots (
    user_id    uuid        not null default auth.uid()
                           references auth.users (id) on delete cascade,
    device_id  text        not null,
    payload    text        not null,
    updated_at timestamptz not null default now(),
    primary key (user_id, device_id)
);

alter table public.snapshots enable row level security;

drop policy if exists "snapshots_select_propios" on public.snapshots;
create policy "snapshots_select_propios"
    on public.snapshots
    for select
    to authenticated
    using (auth.uid() = user_id);

drop policy if exists "snapshots_insert_propios" on public.snapshots;
create policy "snapshots_insert_propios"
    on public.snapshots
    for insert
    to authenticated
    with check (auth.uid() = user_id);

drop policy if exists "snapshots_update_propios" on public.snapshots;
create policy "snapshots_update_propios"
    on public.snapshots
    for update
    to authenticated
    using (auth.uid() = user_id)
    with check (auth.uid() = user_id);

drop policy if exists "snapshots_delete_propios" on public.snapshots;
create policy "snapshots_delete_propios"
    on public.snapshots
    for delete
    to authenticated
    using (auth.uid() = user_id);

grant select, insert, update, delete on public.snapshots to authenticated;
