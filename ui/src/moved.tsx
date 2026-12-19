// "Nothing moves without telling me": what a change would move (a line in its dialog), what the last
// change moved (a note in the status bar), and the list of those tasks. The engine works it all out.
import { For, Show, createEffect, createSignal, onCleanup } from "solid-js";
import { Moved, fmtAt, invoke } from "./api";
import { moved, openDialog } from "./store";
import { Dialog } from "./ui";

const days = (d: number) => `${d > 0 ? "+" : d < 0 ? "−" : "±"}${Math.abs(d)}d`;

/** The moved tasks as a table: old and new start and finish, the new ones in bold. */
export const MovedTable = (p: { m: Moved }) => (
  <div class="mapwrap movedtbl"><table class="tbl"><thead><tr><th>Task</th><th>Start</th><th>New start</th><th>Finish</th><th>New finish</th></tr></thead>
    <tbody><For each={p.m.tasks}>{t => <tr><td>{t.name}</td><td>{fmtAt(t.start)}</td><td classList={{ chg: t.start !== t.new_start }}>{fmtAt(t.new_start)}</td><td>{fmtAt(t.finish, true)}</td><td classList={{ chg: t.finish !== t.new_finish }}>{fmtAt(t.new_finish, true)}</td></tr>}</For></tbody></table>
    <Show when={p.m.count > p.m.tasks.length}><p class="muted">The first {p.m.tasks.length} of {p.m.count} are listed.</p></Show></div>
);

/** One line under a dialog's settings: what `op` would move if applied now (asked again, shortly after each change). */
export const Impact = (p: { op: () => object | null }) => {
  const [m, setM] = createSignal<Moved | null>(null), [open, setOpen] = createSignal(false);
  let seq = 0, timer: ReturnType<typeof setTimeout> | undefined;
  createEffect(() => {
    const op = p.op(), k = ++seq;
    clearTimeout(timer);
    if (!op) { setM(null); return; }
    timer = setTimeout(() => invoke<Moved>("impact", { op }).then(r => k === seq && setM(r)).catch(() => k === seq && setM(null)), 200);
  });
  onCleanup(() => clearTimeout(timer));
  return (
    <div class="impact" classList={{ moves: !!m()?.count }}>
      <Show when={m()} fallback={<span class="muted">Working out what moves…</span>}>{x => <>
        <Show when={x().count} fallback={<span>No task moves.</span>}>
          <span class="what">{x().count} tasks move · finish {fmtAt(x().finish, true)} → {fmtAt(x().new_finish, true)} ({days(x().days)})</span>
          <button class="btn sm" onClick={() => setOpen(!open())}>{open() ? "Hide tasks" : "Show tasks"}</button>
        </Show>
      </>}</Show>
      <Show when={open() && m()?.count}><MovedTable m={m()!} /></Show>
    </div>
  );
};

/** The tasks the last change moved. */
export const movedList = (m: Moved) => openDialog(() => (
  <Dialog title="What moved" wide help="moved">
    <p>{m.count} tasks moved with the last change · finish {fmtAt(m.finish, true)} → {fmtAt(m.new_finish, true)} ({days(m.days)}). Ctrl+Z takes it back.</p>
    <MovedTable m={m} />
  </Dialog>
));

const [hidden, setHidden] = createSignal(0);
/** The status-bar note after a change that moved dates: "N tasks moved · finish +Xd"; a click lists them. */
export const MovedNote = () => (
  <Show when={moved() && moved()!.stamp !== hidden() ? moved() : null}>{m => (
    <span class="mode movednote"><button title="Dates moved with the last change. Click to see which tasks." onClick={() => movedList(m())}>
      {m().count} tasks moved · finish {days(m().days)}</button><button class="x" title="Hide" onClick={() => setHidden(m().stamp)}>✕</button></span>
  )}</Show>
);
