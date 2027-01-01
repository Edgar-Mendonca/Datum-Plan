// Schedule › 4D Link (link4d.rs): the plant model of Datum Layout (a .dlayout file) linked to the tasks that
// build, put up or take away each object, by hand or by rules; the checks; a preview of the objects' states
// on any date (planned or now) with a slider; and the 4D file Datum Layout reads. Every edit is one operation
// (Link4dModel, Link4dLink, Link4dRole, Link4dRules, Link4dOpts); the engine works out every number.
import { For, Show, createResource, createSignal, onCleanup } from "solid-js";
import { act, call, openDialog, closeDialog, setOut, setSel, setView, toast } from "./store";
import { Dialog, Pick, Seg, Tabs, Check } from "./ui";
import { Out, isoLong } from "./api";
import { t, tx } from "./i18n";

type Role = "build" | "temporary" | "remove";
type ObjRow = { n: number; uid: string; tag: string; type: string; kind: string; area: string; line: string; tasks: [number, string, Role][]; how: "uid" | "tag" | "rule" | null };
type Rule = { id: number; kind?: string; area?: string; tag?: string; line?: string; task: number; role?: Role };
type RuleRow = Rule & { task_name: string; objects: number; text: string };
type ORef = { uid: string; tag: string; kind: string };
type Chk = { key: string; name: string; count: number; text: string; tasks: number[]; objects: ORef[] };
type Opts = { auto?: boolean; code?: string; wbs?: number[] };
type Changes = { added: number; removed: number; renamed: number; by_tag: number; list: string[] };
type View = { file: string; name: string; hash: string; read: string; objects: number; linked: number; by_hand: number; by_rule: number; by_tag: number; rows: ObjRow[]; matching: number;
  kinds: [string, number][]; areas: [string, number][]; rules: RuleRow[]; checks: Chk[]; changes: Changes | null; opts: Opts; links: number; picked: [number, string, boolean][] };
type Group = { area: string; kind: string; counts: number[] };
type Active = { uid: number; id: string; name: string; start: number; finish: number; pct: number; objects: number; critical: boolean };
type Preview = { date: string; planned: boolean; counts: number[]; unlinked: number; groups: Group[]; active: Active[]; more: number; timeline: string[]; start: string | null; finish: string | null; status: string | null };

/** The five states, as the engine names them, with their labels and colours (also the legend in Datum Layout's brief). */
export const STATES: [string, string, string][] = [["not_started", "Not started", "#B8C2CE"], ["in_progress", "In progress", "#E08A1E"], ["complete", "Complete", "#2E8B57"], ["temporary", "Temporary", "#7A4FC4"], ["removed", "Removed", "#C0392B"]];
const ROLES: [string, string][] = [["build", "Build"], ["temporary", "Temporary"], ["remove", "Remove"]];
const HOW: Record<string, string> = { uid: "By hand", tag: "By hand (found by tag)", rule: "Rule" };
const addDays = (iso: string, n: number) => { const d = new Date(`${iso}T12:00:00Z`); d.setUTCDate(d.getUTCDate() + n); return d.toISOString().slice(0, 10); };

/** Schedule › 4D Link: `sel` is the tasks selected in the task sheet when it opens (to link objects to, or a rule's task). */
export const link4dDialog = (sel: number[] = []) => openDialog(() => {
  const [tab, setTab] = createSignal("objects");
  const [kind, setKind] = createSignal(""), [area, setArea] = createSignal(""), [linked, setLinked] = createSignal(""), [text, setText] = createSignal("");
  const [v, { refetch }] = createResource(() => [kind(), area(), linked(), text()] as const, ([k, a, l, x]) => call<View>("link4d_view", { filter: { kind: k, area: a, linked: l, text: x, limit: 500, tasks: sel } }));
  const [picked, setPicked] = createSignal<Set<string>>(new Set());
  const [role, setRole] = createSignal<Role>("build");
  const run = async (op: object) => { if (await act(op)) await refetch(); };
  const refs = () => (v()?.rows ?? []).filter(r => picked().has(r.uid || r.tag)).map(r => [r.uid, `${r.type}:${r.kind}:${r.tag.toLowerCase()}`]);
  const work = () => (v()?.picked ?? []).filter(x => !x[2]).map(x => x[0]);
  const toggle = (k: string) => { const s = new Set(picked()); if (s.has(k)) s.delete(k); else s.add(k); setPicked(s); };
  const model = async (again: boolean) => {
    const r = await call<[Out, string]>("link4d_model", { again });
    if (r) { setOut(r[0]); toast(r[1], true); await refetch(); }
  };
  const has = () => !!v()?.file;
  return <Dialog title="4D Link" wide help="link4d" extra={<>
    <button class="btn l4dopen" onClick={() => model(false)}>{has() ? tx("Change Model…") : tx("Choose Model…")}</button>
    <button class="btn l4dreread" disabled={!has()} onClick={() => model(true)}>Re-read</button>
    <button class="btn l4dsample" title={tx("Save the sample plant model (a copy of Datum Layout's example Pump suction and discharge) as a .dlayout file")} onClick={() => call<string>("link4d_sample").then(f => { if (f) toast(t("Saved {0}. Re-read reads it from there.", f), true); })}>Save Sample Model</button>
    <button class="btn pri l4dexport" disabled={!has()} onClick={() => call<string>("link4d_export").then(f => { if (f) toast(t("Wrote {0}: Datum Layout reads it to play the build sequence.", f), true); })}>Export 4D File…</button></>}>
    <Show when={v()}>{d => <>
      <div class="l4dhead">
        <Show when={has()} fallback={<p class="empty">No plant model yet. Choose Model… picks a Datum Layout model (.dlayout); Save Sample Model writes the example plant to try it with.</p>}>
          <b>{d().name || d().file}</b><span class="muted">{d().file}{d().read ? ` · ${t("read {0}", d().read)}` : ""}</span>
          <span class="l4dsum">{t("{0} objects: {1} linked ({2} by hand, {3} by rules{4}), {5} rules.", d().objects, d().linked, d().by_hand, d().by_rule, d().by_tag ? t(", {0} found by tag", d().by_tag) : "", d().rules.length)}</span>
          <Show when={d().changes}>{c => <span class="l4dchg" title={c().list.join("\n")}>{t("Last re-read: {0} added, {1} removed, {2} renamed, {3} found by tag.", c().added, c().removed, c().renamed, c().by_tag)}</span>}</Show>
        </Show>
        <Check label="Write the 4D file on save and Update Period" value={!!d().opts.auto} set={x => run({ Link4dOpts: { opts: { ...d().opts, auto: x } } })} />
      </div>
      <Tabs tabs={[["objects", "Objects"], ["rules", "Rules"], ["checks", t("Checks ({0})", d().checks.filter(c => c.count > 0).length)], ["preview", "Preview"]]} on={tab()} set={setTab} />
      <Show when={tab() === "objects"}>
        <div class="l4dbar">
          <Pick value={kind()} set={setKind} options={[["", t("Every kind ({0})", d().objects)], ...d().kinds.map(([k, n]) => [k, `${k} (${n})`] as [string, string])]} />
          <Pick value={area()} set={setArea} options={[["", "Every area"], ...d().areas.map(([a, n]) => [a, `${a || tx("(no area)")} (${n})`] as [string, string])]} />
          <Seg options={[["", "All"], ["yes", "Linked"], ["no", "Not linked"]]} value={linked()} set={setLinked} />
          <input class="l4dfind" placeholder={tx("Tag or line…")} value={text()} onInput={e => setText(e.currentTarget.value)} />
          <span class="muted">{t("{0} of {1}", d().matching, d().objects)}</span>
        </div>
        <div class="l4dbar">
          <button class="btn l4dlink" disabled={!picked().size || !work().length} title={tx("Link the objects ticked below to the tasks selected in the task sheet (select the tasks before opening 4D Link)")}
            onClick={() => run({ Link4dLink: { objects: refs(), tasks: work(), role: role(), remove: false } })}>{t("Link to Selected Tasks ({0})", work().length)}</button>
          <Pick value={role()} set={x => setRole(x as Role)} options={ROLES} />
          <button class="btn l4drole" disabled={!picked().size} onClick={() => run({ Link4dRole: { objects: refs(), role: role() } })}>Set Role</button>
          <button class="btn l4dunlink" disabled={!picked().size} onClick={() => run({ Link4dLink: { objects: refs(), tasks: [], role: "build", remove: true } })}>Unlink</button>
          <button class="btn" disabled={!d().rows.length} onClick={() => setPicked(picked().size ? new Set<string>() : new Set(d().rows.map(r => r.uid || r.tag)))}>{picked().size ? tx("Clear") : tx("Tick All Shown")}</button>
        </div>
        <div class="mapwrap l4dlist"><table class="tbl"><thead><tr><th /><th>Tag</th><th>Type</th><th>Kind</th><th>Plant area</th><th>Line number</th><th>Task</th><th>Role</th><th>Linked by</th></tr></thead>
          <tbody><For each={d().rows}>{r => <tr classList={{ on: picked().has(r.uid || r.tag), off: !r.tasks.length }} onClick={() => toggle(r.uid || r.tag)}>
            <td><input type="checkbox" checked={picked().has(r.uid || r.tag)} /></td><td>{r.tag}</td><td>{r.type}</td><td>{r.kind}</td><td>{r.area}</td><td>{r.line}</td>
            <td>{r.tasks.map(x => x[1]).join("; ") || <span class="muted">{tx("not linked")}</span>}</td><td>{r.tasks.map(x => tx(ROLES.find(y => y[0] === x[2])?.[1] ?? x[2])).join("; ")}</td><td>{r.how ? tx(HOW[r.how]) : ""}</td></tr>}</For></tbody></table></div>
        <Show when={d().matching > d().rows.length}><p class="muted">{t("The first {0} are listed: filter to see the others.", d().rows.length)}</p></Show>
      </Show>
      <Show when={tab() === "rules"}><Rules d={d()} work={work()} run={run} /></Show>
      <Show when={tab() === "checks"}>
        <ul class="l4dchecks"><For each={d().checks}>{c => <li classList={{ bad: c.count > 0 }}>
          <b>{tx(c.name)}</b><span class="n">{c.count}</span><p>{tx(c.text)}</p>
          <Show when={c.objects.length}><p class="muted">{c.objects.slice(0, 12).map(o => o.tag).join(", ")}{c.objects.length > 12 ? " …" : ""}</p></Show>
          <Show when={c.tasks.length}><button class="btn sm l4dsel" onClick={() => { setSel(c.tasks); closeDialog(); setView("gantt"); }}>{t("Show Its Tasks ({0})", c.tasks.length)}</button></Show>
        </li>}</For></ul>
        <div class="form">
          <label>{tx("Tasks that should have objects")}</label>
          <div class="rowx"><input class="l4dcode" placeholder={tx("Activity code, as Trade or Trade=Piping")} value={d().opts.code ?? ""} onChange={e => run({ Link4dOpts: { opts: { ...d().opts, code: e.currentTarget.value.trim() } } })} />
            <button class="btn l4dwbs" disabled={!(d().picked.some(x => x[2]) || (d().opts.wbs ?? []).length)} title={tx("The tasks under the summaries selected in the task sheet should have objects")}
              onClick={() => run({ Link4dOpts: { opts: { ...d().opts, wbs: d().picked.filter(x => x[2]).map(x => x[0]) } } })}>{t("Under the Selected Summaries ({0})", d().picked.filter(x => x[2]).length)}</button></div>
        </div>
      </Show>
      <Show when={tab() === "preview"}><PreviewPane /></Show>
    </>}</Show>
  </Dialog>;
});

/** The rules table: edited on a copy, sent whole (one operation per change). */
const Rules = (p: { d: View; work: number[]; run: (op: object) => Promise<void> }) => {
  const send = (rules: Rule[]) => p.run({ Link4dRules: { rules: rules.map(r => ({ id: r.id, kind: r.kind ?? "", area: r.area ?? "", tag: r.tag ?? "", line: r.line ?? "", task: r.task, role: r.role ?? "build" })) } });
  const list = () => p.d.rules as Rule[];
  const put = (k: number, x: Partial<Rule>) => send(list().map((r, i) => (i === k ? { ...r, ...x } : r)));
  const mv = (k: number, d: number) => { const l = [...list()]; const j = k + d; if (j < 0 || j >= l.length) return; [l[k], l[j]] = [l[j], l[k]]; send(l); };
  const task = () => p.work[0] ?? 0;
  return <>
    <p class="muted">Each rule links the objects whose kind (or type), area (or unit), tag and line number match its patterns to a task: * is any text, ? one character, a comma separates alternatives (gate, check). Rules are read from the top; the first that matches an object links it, and a link made by hand wins.</p>
    <div class="l4dbar"><button class="btn pri l4dadd" disabled={!task()} title={tx("Add a rule for the task selected in the task sheet")} onClick={() => send([...list(), { id: 0, kind: "", task: task() }])}>{t("Add Rule for {0}", p.d.picked.find(x => x[0] === task())?.[1] ?? tx("the selected task"))}</button></div>
    <Show when={p.d.rules.length} fallback={<p class="empty">No rules yet. Select a task in the task sheet, open 4D Link and Add Rule; then type a kind (pump), a tag (P-1*) or a line number (*-1001-*).</p>}>
      <div class="mapwrap"><table class="tbl l4drules"><thead><tr><th>Kind</th><th>Plant area</th><th>Tag</th><th>Line number</th><th>Task</th><th>Role</th><th class="r">Objects</th><th /></tr></thead>
        <tbody><For each={p.d.rules}>{(r, k) => <tr classList={{ off: r.objects === 0 }}>
          <td><input value={r.kind ?? ""} placeholder="*" onChange={e => put(k(), { kind: e.currentTarget.value })} /></td>
          <td><input value={r.area ?? ""} placeholder="*" onChange={e => put(k(), { area: e.currentTarget.value })} /></td>
          <td><input value={r.tag ?? ""} placeholder="*" onChange={e => put(k(), { tag: e.currentTarget.value })} /></td>
          <td><input value={r.line ?? ""} placeholder="*" onChange={e => put(k(), { line: e.currentTarget.value })} /></td>
          <td>{r.task_name || <span class="muted">{tx("no task")}</span>} <Show when={task() && task() !== r.task}><button class="ib" title={tx("Use the task selected in the task sheet")} onClick={() => put(k(), { task: task() })}>↺</button></Show></td>
          <td><Pick value={r.role ?? "build"} set={x => put(k(), { role: x as Role })} options={ROLES} /></td>
          <td class="r">{r.objects}</td>
          <td class="locbtns"><button class="ib" title={tx("Move up")} onClick={() => mv(k(), -1)}>↑</button><button class="ib" title={tx("Move down")} onClick={() => mv(k(), 1)}>↓</button><button class="ib l4ddel" title={tx("Delete the rule")} onClick={() => send(list().filter((_, i) => i !== k()))}>×</button></td>
        </tr>}</For></tbody></table></div>
    </Show>
  </>;
};

/** The preview: a date slider over the days anything changes (or day by day, week by week), planned or now. */
const PreviewPane = () => {
  const [planned, setPlanned] = createSignal(false);
  const [day, setDay] = createSignal<string | null>(null);
  const today = new Date().toISOString().slice(0, 10);
  const [first] = createResource(() => call<Preview>("link4d_preview", { date: today, planned: false }));
  const cur = () => day() ?? first()?.status ?? first()?.timeline[0] ?? today;
  const [pv] = createResource(() => (first.loading ? null : [cur(), planned()] as const), ([d, pl]) => call<Preview>("link4d_preview", { date: d, planned: pl }));
  const line = () => pv()?.timeline ?? first()?.timeline ?? [];
  const at = () => { const l = line(), d = cur(); const k = l.findIndex(x => x >= d); return k < 0 ? l.length - 1 : k; };
  const [playing, setPlaying] = createSignal(false);
  let timer: number | undefined;
  const stop = () => { setPlaying(false); if (timer) clearInterval(timer); timer = undefined; };
  const play = () => {
    if (playing()) return stop();
    setPlaying(true);
    timer = window.setInterval(() => { const l = line(), k = at(); if (k >= l.length - 1) return stop(); setDay(l[k + 1]); }, 700);
  };
  onCleanup(stop);
  return <div class="l4dprev">
    <div class="l4dbar">
      <Seg options={[["now", "Now"], ["planned", "Planned"]]} value={planned() ? "planned" : "now"} set={x => setPlanned(x === "planned")} />
      <button class="btn sm l4dplay" onClick={play}>{playing() ? tx("Pause") : tx("Play")}</button>
      <button class="btn sm" title={tx("A week back")} onClick={() => setDay(addDays(cur(), -7))}>«</button>
      <button class="btn sm" title={tx("A day back")} onClick={() => setDay(addDays(cur(), -1))}>‹</button>
      <input type="date" class="l4dday" value={cur()} onChange={e => e.currentTarget.value && setDay(e.currentTarget.value)} />
      <button class="btn sm" title={tx("A day on")} onClick={() => setDay(addDays(cur(), 1))}>›</button>
      <button class="btn sm" title={tx("A week on")} onClick={() => setDay(addDays(cur(), 7))}>»</button>
      <Show when={pv()?.status}><button class="btn sm" onClick={() => setDay(pv()!.status)}>Status Date</button></Show>
    </div>
    <Show when={line().length}><input type="range" class="l4dslide" min="0" max={line().length - 1} value={at()} onInput={e => setDay(line()[+e.currentTarget.value])} title={tx("Each step is a day a linked task starts or finishes")} /></Show>
    <Show when={pv()} fallback={<p class="empty">Choose a model and link its objects to see them by date.</p>}>{x => <>
      <div class="l4dstates"><For each={STATES}>{([k, l, c], i) => <span class="l4dst" data-k={k}><i style={{ background: c }} />{tx(l)} <b>{x().counts[i()]}</b></span>}</For>
        <Show when={x().unlinked}><span class="muted">{t("{0} not linked", x().unlinked)}</span></Show></div>
      <div class="l4dcols">
        <div class="mapwrap"><table class="tbl l4dgroups"><thead><tr><th>Plant area</th><th>Kind</th><For each={STATES}>{([, l]) => <th class="r">{tx(l)}</th>}</For></tr></thead>
          <tbody><For each={x().groups}>{g => <tr><td>{g.area || <span class="muted">{tx("(no area)")}</span>}</td><td>{g.kind}</td><For each={g.counts}>{n => <td class="r">{n || ""}</td>}</For></tr>}</For></tbody></table></div>
        <div class="l4dact"><b>{t("In progress on {0}", isoLong(x().date))}</b>
          <Show when={x().active.length} fallback={<p class="muted">Nothing is being built that day.</p>}>
            <ul><For each={x().active}>{a => <li classList={{ crit: a.critical }} onDblClick={() => { setSel([a.uid]); closeDialog(); setView("gantt"); }} title={tx("Double-click to show it in the Gantt chart")}>
              <span>{a.id} {a.name}</span><span class="muted">{t("{0} objects · {1}%", a.objects, a.pct)}</span></li>}</For></ul>
            <Show when={x().more}><p class="muted">{t("and {0} more", x().more)}</p></Show>
          </Show></div>
      </div>
    </>}</Show>
  </div>;
};
