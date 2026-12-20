// Shared plans (0.14.1): a plan on a shared drive used by a few planners, no server, no accounts. The
// engine (shared.rs, merge.rs) decides and merges; this file asks. For everyone: when the plan's file
// changed on disk since it was read or saved, Compare / Reload / Keep mine. A shared plan's save merges
// by itself when nothing conflicts; the same item changed by both asks here (the review screen of
// revision.tsx). File › Info switches it on, keeps the name, lists the saves and who has it open.
import { For, Show, createSignal, createResource } from "solid-js";
import { t, tx } from "./i18n";
import { call, out, P, setOut, toast, openDialog, closeDialog, opts, setOpts, ghost, setGhost, setBackstage, setView, act } from "./store";
import { Dialog, askYes, Check } from "./ui";
import { ChangeSet, DiskInfo, Out, TeamEntry, Who, invoke } from "./api";
import { series } from "./palette";
import { review } from "./revision";

/** The engine's refusal to overwrite a file someone else saved (doc.rs DISK_CHANGED). */
export const DISK = /changed on disk since you opened it/;

/** A date and time ("2026-12-01T09:30:00") as the window shows it. */
const when = (s: string | null) => s ? new Date(s).toLocaleString([], { dateStyle: "medium", timeStyle: "short" }) : "";
const fileName = (f: string) => f.split(/[\\/]/).pop() ?? f;

/** Compare: the changes of the file on disk (or a cloud drive's conflict copy) against this copy, ticked or
 *  not, conflicts mine or theirs; taken in as one Undo step. True when taken. */
export const compareDisk = async (copy?: string) => {
  const set = await call<ChangeSet>("disk_compare", { path: copy ?? null });
  if (!set) return false;
  if (!set.changes.some(c => c.by !== "ours")) { await invoke("disk_keep").catch(() => {}); toast("Nothing changed on the other side that this copy does not have.", true); return true; }
  const got = await review(copy ? t("Compare with {0}", copy) : tx("Compare with the file on disk"), set, tx("the plan as you opened or last saved it"), tx("Mine"), copy ? tx("The copy") : tx("On disk"));
  if (!got) return false;
  if (got.protectedTaken && !(await askYes("Protected date", "Some ticked changes change protected dates. Take them anyway? Ctrl+Z takes them back.", "Take them"))) return false;
  const o = await call<Out>("disk_merge", { pick: got.pick, confirm: got.protectedTaken });
  if (!o) return false;
  setOut(o);
  toast(t("{0} changes taken. Ctrl+Z takes them back.", Object.values(got.pick).filter(Boolean).length), true);
  return true;
};

let asking = false;
/** The plan's file changed on disk since this copy read or saved it: Compare / Reload / Keep mine.
 *  `save`: it came from a save, which runs again after Compare or Keep mine. */
export const onDisk = async (save = false) => {
  if (asking) return;
  const d = await call<DiskInfo>("disk_check");
  if (!d) return;
  const again = () => { if (save) import("./cmds").then(m => m.C.save()); };
  if (d.state === "same" || d.state === "gone") return again();
  if (d.state !== "changed") { toast(t("{0} on disk cannot be read as this plan ({1}). It is left as it is; saving puts this plan in a copy beside it.", fileName(d.file), d.detail)); if (save) again(); return; }
  asking = true;
  openDialog(() => {
    const go = async (f: () => Promise<boolean | void>) => { closeDialog(); asking = false; await f(); };
    return <Dialog title="Changed on disk" help="shared" okText="Compare" cancel="Later" onCancel={() => { asking = false; }}
      ok={() => { go(async () => { if (await compareDisk()) again(); }); return false; }}
      extra={<>
        <button class="btn" onClick={() => go(async () => { if (d.dirty && !(await askYes("Reload", "Reload takes the version on disk in place of yours. Ctrl+Z brings yours back.", "Reload"))) return; const o = await call<Out>("disk_reload"); if (o) { setOut(o); toast("Reloaded from disk. Ctrl+Z brings your version back.", true); } })}>Reload</button>
        <button class="btn" onClick={() => go(async () => { const o = await call<Out>("disk_keep"); if (o) { setOut(o); again(); } })}>Keep mine</button></>}>
      <p>{tx("This plan changed on disk since you opened it.")}{d.by.length ? " " + t("Saved by {0}.", d.by.join(", ")) : ""}</p>
      <p class="muted">Compare shows the changes on both sides: theirs are ticked, yours stay, and where both changed the same thing you choose mine or theirs. Reload takes the version on disk. Keep mine writes yours over it at the next save.</p>
    </Dialog>;
  });
};

const told = new Set<string>();
/** On focus and every minute: the shown plan's file against this copy. A shared plan with no unsaved
 *  changes reloads by itself; otherwise Compare / Reload / Keep mine is asked once per change. A cloud
 *  drive's conflict copy beside the plan is mentioned once. */
export const checkDisk = async () => {
  if (asking || !out()?.path) return;
  const d = await invoke<DiskInfo>("disk_check").catch(() => null);
  if (!d) return;
  for (const c of d.copies ?? []) if (!told.has(c)) { told.add(c); toast(t("A cloud drive kept a second copy of this plan when two computers saved it at once: {0}. File › Info compares it.", c)); }
  if (d.state !== "changed") return;
  if (d.shared && !d.dirty) {
    const o = await invoke<Out>("disk_reload").catch(() => null);
    if (o) { setOut(o); toast(d.by.length ? t("{0} saved this plan: reloaded. Ctrl+Z goes back.", d.by.join(", ")) : tx("This plan was saved elsewhere: reloaded. Ctrl+Z goes back."), true); }
    return;
  }
  const key = `${d.file}|${out()?.rev}`;
  if (told.has(key)) return;
  told.add(key);
  onDisk();
};

/** Who last changed the tasks, shown on the Gantt (a stripe in each person's colour). */
const [who, setWho] = createSignal<Who | null>(null);
export const showWho = async (since: string) => {
  const w = await call<Who>("team_who", { since });
  if (!w) return;
  if (!w.marks.length) return toast(t("Nobody saved changes to tasks since {0}.", since), true);
  setWho(w);
  setGhost({ name: "who", bars: new Map(), marks: new Map(w.marks.map(([u, k]) => [u, 10 + k])) });
  setBackstage(null);
  setView("gantt");
};
/** The legend under the Gantt while it is coloured by who changed what. */
export const WhoPane = () => (
  <Show when={ghost()?.name === "who" && who()}>{w => <div class="chghead whopane"><b>{tx("Last changed by")}</b>
    <For each={w().names}>{(n, i) => <span class="whochip"><i style={{ background: series()[i() % 7] }} />{n} <span class="muted">{w().counts[i()]}</span></span>}</For>
    <span class="grow" /><button class="x" title="Stop colouring by who changed it" onClick={() => { setGhost(null); setWho(null); }}>×</button></div>}</Show>
);

/** One save's changes. */
const entryDialog = async (i: number) => {
  const e = await call<TeamEntry>("team_entry", { i });
  if (!e) return;
  openDialog(() => <Dialog title={t("Saved by {0}", e.who)} wide>
    <p class="muted">{when(e.at)} · {e.summary}</p>
    <div class="fieldlist"><table class="tbl chgtbl"><thead><tr><th>Change</th><th>Task</th><th>Was</th><th>Now</th></tr></thead>
      <tbody><For each={e.items ?? []}>{x => <tr><td>{tx(x.kind)}</td><td>{x.task}</td><td class="muted">{x.was || "—"}</td><td>{x.now || "—"}</td></tr>}</For></tbody></table></div>
  </Dialog>);
};

/** File › Info: the file, sharing (on per plan, the name, who has it open), the saves, conflict copies. */
export const InfoPage = () => {
  const team = () => P()?.team ?? {};
  const [disk, { refetch }] = createResource(() => [out()?.path, team().on], () => out()?.path ? invoke<DiskInfo>("disk_check").catch(() => null) : null);
  const [name, setName] = createSignal(opts().who ?? "");
  const [since, setSince] = createSignal(new Date(Date.now() - 7 * 864e5).toISOString().slice(0, 10));
  const setTeam = async (on: boolean, presence: boolean) => { const o = await call<Out>("team_set", { on, presence }); if (o) { setOut(o); refetch(); } };
  const keepName = async () => { const next = { ...opts(), who: name().trim() }; const o = await call<Out>("set_options", { opts: next }); if (o) { setOpts(next); setOut(o); toast("Your name is kept on this computer.", true); } };
  const log = () => [...(team().log ?? [])].reverse().slice(0, 30);
  return <div class="about infopage">
    <h1>Info</h1>
    <p class="muted">{out()?.path ?? tx("This plan has not been saved yet.")}</p>
    <section class="osec"><h3>Sharing</h3>
      <p class="muted">For a plan on a shared drive that a few planners update. Datum Plan stays on this computer: no accounts, no server. Saving checks the file first: changes others saved to other parts are merged in, and where you both changed the same thing you choose mine or theirs.</p>
      <Check label="This plan is shared by a team" value={!!team().on} set={v => setTeam(v, v ? team().presence ?? true : !!team().presence)} disabled={!out()} />
      <Show when={team().on}>
        <div class="opt"><div><b>Your name</b><small>Kept on this computer only and shown in the plan's history. Empty: Planner 1, 2, 3… for this plan.</small></div>
          <div class="ctl"><span class="inline"><input value={name()} maxLength={60} placeholder="Planner 1" onInput={e => setName(e.currentTarget.value)} /><button class="btn sm" onClick={keepName}>Keep</button></span></div></div>
        <Check label="Show who has it open (a small note file next to the plan, removed on close)" value={!!team().presence} set={v => setTeam(true, v)} />
        <Show when={team().presence}><p class="muted">{disk()?.here?.length ? t("Open now: {0}", disk()!.here.map(n => `${n.name} (${t("since {0}", when(n.since))})`).join(", ")) : tx("Nobody else has it open now.")}</p></Show>
      </Show>
      <Show when={disk()?.state === "changed"}><p class="dwarn">{tx("This plan changed on disk since you opened it.")} <button class="btn sm" onClick={() => onDisk()}>Compare…</button></p></Show>
      <Show when={disk()?.copies?.length}><div class="dwarn"><p>{tx("A cloud drive kept these copies when two computers saved the plan at once:")}</p>
        <For each={disk()!.copies}>{c => <p>{c} <button class="btn sm" onClick={() => compareDisk(c)}>Compare…</button></p>}</For></div></Show>
    </section>
    <Show when={team().on || log().length}><section class="osec"><h3>Saves</h3>
      <p class="muted">Each save of a shared plan: who, when and what changed. Click one to see its changes.</p>
      <div class="inline"><span>{tx("Colour the Gantt by who changed tasks since")}</span><input type="date" value={since()} onChange={e => setSince(e.currentTarget.value)} /><button class="btn sm" onClick={() => showWho(since())}>Show</button></div>
      <Show when={log().length} fallback={<p class="empty">No saves yet.</p>}>
        <table class="tbl teamlog"><thead><tr><th>Who</th><th>When</th><th>Changes</th></tr></thead>
          <tbody><For each={log()}>{(e, i) => <tr class="link" onClick={() => entryDialog(i())}><td>{e.who}</td><td>{when(e.at)}</td><td class="muted">{e.summary.split(", ").map(x => { const k = x.lastIndexOf(" "); return `${tx(x.slice(0, k))} ${x.slice(k + 1)}`; }).join(", ")}</td></tr>}</For></tbody></table>
      </Show>
    </section></Show>
  </div>;
};

/** Turns shared mode on from Tell Me. */
export const shareOn = () => out() && act({ Team: { on: true, presence: true } }).then(ok => ok && toast("This plan is shared by a team now (File › Info).", true));
