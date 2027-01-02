import { createRequire } from 'node:module'
// t3code's own code, asked piece by piece: node beside.mjs T3CODE PIECE, a JSON list of strings on each line of the
// input, and its answer on each line of the output. Everything else is in Blood, beside.blood.
import { readFileSync, readdirSync, realpathSync } from 'node:fs'
import { registerHooks } from 'node:module'
import { pathToFileURL } from 'node:url'
// Its translations need a running app; here every sentence stays as it is written.
const said = "const val = v => v !== null && typeof v === 'object' ? String(Object.values(v)[0]) : String(v), tag = (s, ...v) => s.reduce((a, x, i) => a + x + (i < v.length ? val(v[i]) : ''), ''); export const msg = (s, ...v) => Array.isArray(s) ? tag(s, ...v) : typeof s === 'string' ? s : tag, part = tag, plural = (n, f) => Number(val(n)) === 1 ? f.one : f.other, isMsg = () => false, mSource = s => s, mFallback = s => s, useGT = () => tag, useMessages = () => tag, T = 0, Var = 0, Plural = 0, Num = 0, Branch = 0"
const blank = text => ({ url: 'data:text/javascript,' + encodeURIComponent(text), shortCircuit: true })
// A formula in what you wrote is drawn, which asks for the whole page; nothing here is about that. Its own files are named without what they end with.
registerHooks({ resolve: (name, from, next) => /^gt-(i18n|react)/.test(name) ? blank(said) : name.endsWith('/composer-markdown-math') ? blank('') : !from.parentURL?.includes("/node_modules/") && /^\.\.?\/[\w/.-]*\/?[\w-]+$/.test(name) && !/\.\w+$/.test(name) ? next(name + '.ts', from) : next(name, from) })
const [root, piece] = process.argv.slice(2)
const of = path => import(pathToFileURL(`${root}/${path}`).href)
// Its own files that work on a page get one.
const page = async () => {
  const { JSDOM } = await of(readdirSync(`${root}/node_modules/.pnpm`).filter(n => n.startsWith('jsdom@')).map(n => `node_modules/.pnpm/${n}/node_modules/jsdom/lib/api.js`)[0]).then(m => m.default ?? m)
  const { window } = new JSDOM('')
  for (const k of ['document', 'Node', 'Element', 'HTMLElement', 'Range']) globalThis[k] = window[k]
  const c = await of('packages/shared/src/markdownClipboard.ts'), { renderToHtml: read } = await of('apps/web/node_modules/@pierre/words/dist/index.js')
  // Where a bare address ends is what its own reader of Markdown says.
  c.setBareLinkMeasure(text => { const b = document.createElement('div'); b.innerHTML = new TextDecoder().decode(read(text)); const a = b.querySelector('p')?.firstChild; return a?.nodeName === 'A' ? a.textContent.length : undefined })
  return c
}
const pieces = {
  async words() { const { findThreadSearchOccurrences: f } = await of('packages/shared/src/threadSearch.ts'); return (text, what) => { const long = []; return f(text, what, long).map((at, i) => `${at}+${long[i] ?? what.length}`).join(' ') } },
  async messages() { const { messageMatcher: f, messageSearchTokens: t } = await of('packages/shared/src/paletteSearch.ts'); return (text, what) => { if (!t(what).long.length) return '-'; const m = f(what)(text); return m ? `${Math.round(m.quality * 100)} at ${m.offset}` : '-' } },
  async keys() { const { detectPastedSecret: f } = await of('packages/client-runtime/src/secretRequest.ts'); return text => { const k = f(text); return k ? `${k.name.toUpperCase()} ${k.value}` : '-' } },
  async menu() { const { resolveSnoozePresets: f } = await of('packages/client-runtime/src/state/threadSettled.ts'); const two = n => String(n).padStart(2, '0'); return (place, now, ...offers) => { process.env.TZ = place; const presets = offers.map(o => { const [day, x] = o.split(' '); return day === 'after' ? { kind: 'after', minutes: +x } : { kind: 'at', day, time: x } }); return f(new Date(+now), { formatTime: d => `${two(d.getHours())}:${two(d.getMinutes())}`, locale: 'en-US', presets }).map(p => p.snoozedUntil.startsWith('9999') ? 'never' : `${Date.parse(p.snoozedUntil)}`).join(' ') } },
  async own() { const { resolveCustomSnooze: f } = await of('packages/client-runtime/src/state/threadSettled.ts'); return (place, now, mode, a, b) => { process.env.TZ = place; const at = f(mode === 'date' ? { mode, date: a, time: b } : { mode: 'duration', amount: a, unit: b }, new Date(+now)); return at ? `${Date.parse(at)}` : '-' } },
  async wait() { const { snoozeWakeLabel: f } = await of('packages/client-runtime/src/state/threadSettled.ts'); return (until, now) => f(new Date(+until).toISOString(), { now: new Date(+now).toISOString() }) },
  async lists() { const { listContinuationForEnter: n, listIndentForTab: i, listOutdentForTab: o } = await of('packages/client-runtime/src/composerEditor/listContinuation.ts'); return (how, text, a, b) => { const e = how === 'new' ? a === b ? n(text, +a) : null : (how === 'in' ? i : o)(text, +a, +b); return e ? `${e.cursorAfter} ${text.slice(0, e.start)}${e.replacement}${text.slice(e.end)}` : '-' } },
  async opens() { const { buildRemoteOpenUrl: f } = await of('packages/contracts/src/editor.ts'); return (editor, host, username, absolutePath, file) => f({ editor, host, absolutePath, isFile: file === 'file', ...username && { username } }) },
  async linked() { const { sanitizeLinkedPrompt: f } = await of('packages/shared/src/promptLinks.ts'); return raw => { const p = f(raw); return `${p.hiddenCharacters} ${p.text}` } },
  async titled() { const { extractFenceTitle: f } = await of('apps/web/src/components/chat/MarkdownCodeBlock.logic.ts'); return info => f(info) ?? '' },
  async themes() {
    const { parseThemeImport: f } = await of('packages/shared/src/vscodeThemeImport.ts'), { themeColorToHex: hex } = await of('packages/shared/src/themeColors.ts')
    // Colors that t3code made up itself, where the theme says none, are its own business.
    const all = text => { const s = text.replace(/\/\/[^\n]*|\/\*[^]*?\*\//g, ''); return k => new RegExp('"' + k.replace('.', '\\.') + '": "#?(?:[0-9a-fA-F]{8}|[0-9a-fA-F]{6}|[0-9a-fA-F]{3,4})"').test(s) }
    return text => {
      let t; try { t = f(text) } catch { return 'none' }
      const has = all(text), c = k => (hex(t.colors[k]) ?? t.colors[k]).toLowerCase(), code = t.syntax?.[t.appearance] ?? {}, ink = k => (code[k]?.color ?? '-').toLowerCase()
      return [t.appearance, c('canvas'), has('editorWidget.background') || has('dropdown.background') ? c('surfaceRaised') : '-', c('text'), c('accent'), ink('keyword'), ink('string'), ink('comment'), ink('number'), ink('type'), ink('function')].join(' ')
    }
  },
  async prices() {
    const { parseRateTable: list, createOverrideRateTable: mine, priceUsageWithCacheSavings: price } = await of('apps/server/src/usage/usagePricing.ts'), fine = x => String(Math.floor(x * 1e9 + 0.5))
    return (doc, own, model, fresh, kept, put, hour, wrote, paid, pace) => {
      const [name, a, b, c, d] = own.split(' '), n = x => x === undefined ? undefined : +x
      const over = own ? mine({ [name]: { inputCostPerMillionTokens: +a, outputCostPerMillionTokens: +b, cacheReadCostPerMillionTokens: n(c), cacheWriteCostPerMillionTokens: n(d) } }) : undefined
      const r = price(list(JSON.parse(doc)), { model, totals: { uncachedInputTokens: +fresh, cachedInputTokens: +kept, cacheCreationTokens: +put, outputTokens: +wrote, reasoningTokens: 0 }, cacheCreation1hTokens: +hour, speed: pace || 'standard', reportedCostUsd: paid === '' ? null : +paid }, over)
      const p = r.categoryCostUsd
      return [r.costSource === 'unpriced' ? 'none' : fine(r.costUsd), p ? [p.input, p.cacheRead, p.cacheWrite, p.output].map(fine).join(' ') : '-', r.cacheSavingsUsd === null ? '-' : fine(r.cacheSavingsUsd)].join(' ')
    }
  },
  async tests() { const { isTestChangedFile: f } = await of('packages/shared/src/changedFileKind.ts'); return path => f(path) ? 'test' : '' },
  async found() {
    const pkg = readdirSync(`${root}/node_modules/.pnpm`).find(n => n.startsWith('@pierre+diffs@'))
    const { searchDocument } = await of(`node_modules/.pnpm/${pkg}/node_modules/@pierre/diffs/dist/search/index.js`)
    const doc = (text, lines, starts) => ({
      lineCount: lines.length,
      getLineText: i => lines[i],
      getLineStartOffset: i => starts[i],
      textLength: text.length,
      charAt: o => (o < 0 || o >= text.length ? '' : text[o]),
    })
    const spans = (text, ranges) => ranges.map(([a, b]) => {
      const from = Buffer.byteLength(text.slice(0, a), 'utf8')
      return `${from}+${Buffer.byteLength(text.slice(0, b), 'utf8') - from}`
    }).join(' ')
    return (text, pat, exact, word, pattern) => {
      const flags = (exact === 'yes' ? '' : 'i') + (pattern === 'yes' ? 'm' : '')
      try { if (pattern === 'yes') new RegExp(pat, flags) } catch { return 'refused|refused' }
      const opts = { text: pat, regex: pattern === 'yes', wholeWord: word === 'yes', caseSensitive: exact === 'yes' }
      const fold = s => [...s].map(c => { const n = c.codePointAt(0); return n > 0xffff ? '\uE000' : n === 0x130 ? '\uE001' : c }).join('')
      const patOpts = { ...opts, text: fold(pat) }
      const lines = text.split('\n'), starts = []
      let at = 0
      for (const l of lines) { starts.push(at); at += l.length + 1 }
      const plain = spans(text, searchDocument(doc(text, lines, starts), opts))
      // The same search over code points: one cell per 🙂 and per İ, so no half letters or fold growth.
      let small = '', map = [], orig = 0
      for (const ch of text) {
        const c = ch.codePointAt(0)
        const one = c > 0xffff ? '\uE000' : c === 0x130 ? '\uE001' : ch
        for (let k = 0; k < one.length; k++) map.push(orig)
        small += one
        orig += Buffer.byteLength(ch, 'utf8')
      }
      map.push(orig)
      const ls = small.split('\n'), st = []
      at = 0
      for (const l of ls) { st.push(at); at += l.length + 1 }
      const u = searchDocument(doc(small, ls, st), patOpts)
        .map(([a, b]) => { const from = map[a] ?? 0; const to = map[Math.min(b, map.length - 1)] ?? from; return `${from}+${to - from}` })
        .join(' ')
      return `${plain}|${u}`
    }
  },
  // Each part as it comes, with time enough in between that nothing is held back for coming too soon.
  async written() {
    const { makeAssistantStreamingFilter: f } = await of('apps/server/src/orchestration-v2/assistantStreaming.ts')
    return (...parts) => {
      const some = f('paragraph', 1e9)
      let text = '', shown = '', at = 0
      return parts.map(p => { text += p; const x = some.filter({ type: 'message.updated', message: { id: 'm', role: 'assistant', text, streaming: true } }, at += 1000); if (x) shown = x.message.text; return shown }).join('|')
    }
  },
  async spoken() {
    const dir = readdirSync(`${root}/node_modules/.pnpm`).find(n => n.startsWith('speech-rule-engine@'))
    const real = realpathSync(`${root}/node_modules/.pnpm/${dir}/node_modules/speech-rule-engine`)
    globalThis.require = createRequire(real + '/package.json')
    const { Engine } = await import(pathToFileURL(`${real}/mjs/common/engine.js`).href)
    Engine.getInstance().setCustomLoader(async n => readFileSync(`${real}/lib/mathmaps/${n}.json`, 'utf8'))
    const sre = await import(pathToFileURL(`${real}/mjs/common/system.js`).href)
    await sre.setupEngine({ locale: 'en', domain: 'clearspeak', modality: 'speech' }); await sre.engineReady()
    const katex = createRequire(`${root}/apps/web/package.json`)('katex')
    return tex => { try { return sre.toSpeech(katex.renderToString(tex, { output: 'mathml', throwOnError: true }).match(/<math[\s\S]*<\/math>/)[0].replace(/<annotation[\s\S]*?<\/annotation>/, '')) } catch (e) { return "" } }
  },
  async way() { const { textDirection: f } = await of('packages/shared/src/textDirection.ts'); return text => f(text) ?? '' },
  async copied() { const { serializeRenderedMarkdownFragment: f } = await page(); return (...parts) => { const box = document.createElement('div'); box.innerHTML = parts.join('\n'); return f(box) } },
  async tables() { const c = await page(); return (how, html) => { const box = document.createElement('div'); box.innerHTML = html; const t = box.firstChild; return how === 'markdown' ? c.serializeTableElementToMarkdown(t) : how === 'csv' ? c.serializeTableElementToCsv(t) : c.serializeTableElementForChat(t).text } },
  // What a field says after each key: back, forth, a letter, all of it gone, or one more message was sent.
  async history() {
    const { stepComposerPromptHistory: f } = await of('apps/web/src/components/chat/composerPromptHistory.ts')
    return (keys, ...sent) => {
      const entries = [], add = prompt => { if (entries.at(-1)?.prompt === prompt) entries.pop(); entries.push({ id: String(add.n = (add.n ?? 0) + 1), prompt, mentions: {} }) }
      sent.forEach(add)
      let now = '', position = null
      return [...keys].map(k => {
        if (k === 't') now += 'x'; else if (k === 'c') now = ''; else if (k === 's') add('new'); else { const s = f({ direction: k === 'b' ? 'backward' : 'forward', entries, position, currentPrompt: now }); if (s) { now = s.prompt; position = s.position } }
        return now
      }).join('|')
    }
  },
  async settled() {
    const { resolveAutoSettlementAt: f } = await of('apps/server/src/orchestration-v2/ThreadSettlementService.ts')
    const D = await of('packages/shared/node_modules/effect/dist/DateTime.js').catch(() => of('node_modules/effect/dist/DateTime.js'))
    const ms = x => x === '' ? null : D.makeUnsafe(+x)
    return (now, activity, days, pinned, broughtBack, status, snoozedUntil) => {
      const at = ms(+activity), nowAt = ms(+now)
      const t = {
        id: 't', projectId: 'p', branch: null, worktreePath: null,
        lineage: { relationshipToParent: 'root', sideChat: false, workflowStep: false },
        pullRequests: [], linkedPullRequest: null, branchPullRequest: null,
        createdAt: at, updatedAt: at, archivedAt: null,
        settledOverride: broughtBack === 'away' ? 'settled' : broughtBack === 'yes' ? 'active' : null,
        pinnedAt: pinned === 'yes' ? at : null, autoSettleDisabledAt: null,
        snoozedUntil: ms(snoozedUntil), snoozedAt: snoozedUntil === '' ? null : at,
        latestRunId: status === 'work' ? 'r' : null,
        latestRunRequestedAt: status === 'work' ? at : null, latestRunStartedAt: status === 'work' ? at : null,
        latestRunCompletedAt: status === 'done' ? at : null, latestRunQuiet: false,
        latestUserMessageAt: at, status, activityRunStartedAt: null,
        activityRunStatus: status === 'work' ? 'running' : null,
        pendingRuntimeRequest: status === 'ask' ? { id: 'q', kind: 'user_input' } : null,
        pendingBackgroundTasks: [], pendingGuestMessageCount: 0,
        lastSnoozeWakeAt: null, latestResumingMessageAt: null,
      }
      const r = f({ thread: t, pullRequest: null, nowMs: +now, autoSettleAfterDays: days === '' ? null : +days, autoSettleOnMerge: false })
      return r === null ? '-' : 'yes'
    }
  },
  async rings() {
    const { projectThreadAwarenessV2: f } = await of('packages/shared/src/agentAwareness.ts')
    const D = await of('packages/shared/node_modules/effect/dist/DateTime.js').catch(() => of('node_modules/effect/dist/DateTime.js'))
    const at = D.makeUnsafe(Date.parse('2027-01-01T00:00:00.000Z'))
    const word = { starting: 'start', running: 'run', waiting_for_input: 'need', waiting_for_approval: 'need', completed: 'done', failed: 'fail' }
    return (...shells) => {
      let before = ''
      return shells.map(raw => {
        const [state, settled, stop, quiet, request, needs, holds] = JSON.parse(raw)
        const status = { idle: 'idle', work: 'running', ask: 'running', done: 'completed', failed: 'failed' }[state] ?? 'idle'
        const asking = state === 'ask' && request === '' ? 'user_input' : request
        const tasks = needs === 'yes' ? [{ taskId: 'b', kind: 'background_task', needsUserAction: true }] : holds === 'yes' ? [{ taskId: 'b', kind: 'background_task', needsUserAction: false }] : []
        const s = f({
          environmentId: 'env', project: { title: 'P' },
          thread: {
            environmentId: 'env', id: 't', title: 'Title', updatedAt: at,
            status, activityRunStatus: status,
            modelSelection: { model: 'm' },
            lineage: { relationshipToParent: 'root' },
            settledOverride: settled === 'yes' ? 'settled' : 'active',
            latestRunStopRequested: stop === 'yes', latestRunQuiet: quiet === 'yes',
            pendingRuntimeRequest: asking === '' ? null : { id: 'r', kind: asking },
            pendingBackgroundTasks: tasks,
          },
        })
        const phase = s ? word[s.phase] ?? '' : ''
        const ring = phase !== before ? phase : ''
        before = phase
        return ring
      }).join('|')
    }
  },
  async due() {
    const { nextScheduledRunAt: f } = await of('apps/server/src/scheduledTasks/Schedule.ts'), D = await of('packages/shared/node_modules/effect/dist/DateTime.js').catch(() => of('node_modules/effect/dist/DateTime.js'))
    return (place, now, slot, every, time, days) => { const at = D.makeZonedUnsafe(+now, { timeZone: D.zoneMakeNamedUnsafe(place) }); const r = every ? f({ type: 'interval', everyMs: +every * 60000 }, at, D.makeUnsafe(+slot)) : f({ type: 'fixed_time', timeOfDay: time, weekdays: days ? days.split(',').map(Number) : [] }, at); return r === null ? '-' : `${D.toEpochMillis(r)}` }
  },
}
const answer = await pieces[piece]()
const out = readFileSync(0, 'utf8').split('\n').filter(Boolean).map(line => { try { return JSON.stringify(answer(...JSON.parse(line))) } catch (e) { return JSON.stringify(`threw ${e.message}`) } })
process.stdout.write(out.join('\n') + '\n')
