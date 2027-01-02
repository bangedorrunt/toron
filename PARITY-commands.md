# The 81 commands of t3code, and what does them here

Kept from t3code's `COMMAND_LABELS`, `USAGE_COMMAND_LABELS` and `LATE_COMMAND_LABELS` in `apps/web/src/components/settings/KeybindingsSettings.logic.ts` (commit `1366d26f`), read beside their handlers. Their names are held in `beside/kept/commands.txt`, and this table is checked against them and against the command ids of `app/keys.blood` by the test of the same name. Keys written directly in the second column (`mod+Enter`, `mod+shift+ArrowUp`, `mod+shift+ArrowDown`) are built into the composer (`app/view.blood`) or `Model.key` rather than named commands.

| In t3code | Here | Difference |
| --- | --- | --- |
| `workspace.focusNext` | `after` | t3code F6 steps the panes of the workspace; here F6 steps the parts of the page |
| `workspace.focusPrevious` | `before` | as above, backwards |
| `composer.sendAlternate` | `mod+Enter` | t3code has a Queue and a Steer command opposite to what Enter is set to; here the composer's own `mod+Enter` (`app/view.blood` `with_mod`) does the other way: while an agent works it is the opposite of the `busy` choice, with nobody at work it goes on to the next thread, from a new thread it stays, and `enter = mod` sends plainly. `first` also says a waiting word at once. Held by “mod+Enter in the box is the other way from Enter, and l leads to what is left of your subscriptions” and “words wait their turn when you want that, and may be said at once after all” |
| `composer.sendBackground` | `send_stay` | t3code sends from a draft thread without opening it; here there is no draft-thread route, so Send stays in the thread you read |
| `composer.sendAndNewThread` | `send_new` |  |
| `composer.sendAndNextThread` | `send_next` |  |
| `composer.dictation` | left out: dictation is the browser or operating system; toron reads answers aloud, it does not take speech in |  |
| `thread.steerQueuedMessage` | `first` | t3code replaces what the running turn is doing with the queued word; here that word is dropped and said at once as a new ask, so it loses what the old turn had said |
| `thread.editQueuedMessage` | `reword` |  |
| `thread.copyReference` | `link` |  |
| `thread.recent.next` | `recent` | stands twice: here `mod+e` holds and shows the recent list, and j/k step it rather than two separate commands |
| `thread.recent.previous` | `recent` | stands twice with recent.next, as above |
| `sidebar.toggle` | `list` |  |
| `navigation.back` | `back` |  |
| `navigation.forward` | `forth` |  |
| `terminal.toggle` | left out: agents work in the panes of the harnesses, toron has no terminal of its own |  |
| `terminal.split` | left out: no built-in terminal |  |
| `terminal.splitVertical` | left out: no built-in terminal |  |
| `terminal.new` | left out: no built-in terminal |  |
| `terminal.close` | left out: no built-in terminal |  |
| `terminal.previous` | left out: no built-in terminal |  |
| `terminal.next` | left out: no built-in terminal |  |
| `rightPanel.toggle` | `panel` | stands twice: here the one panel holds crew, changes, files, mail and panes |
| `rightPanel.new` | left out: the panel holds crew, changes, files, mail and panes, none of them made anew |  |
| `threadPanel.toggle` | `panel` | stands twice with rightPanel.toggle: here it opens the crew part of the same panel |
| `rightPanel.toggleMaximized` | `full` |  |
| `rightPanel.close` | `close` |  |
| `pullRequest.copyNumber` | left out: work lands on main itself, there are no pull requests |  |
| `diff.toggle` | `changes` | t3code toggles the diff of a pull request or working tree; here it opens the changes of the thread you read |
| `preview.toggle` | left out: there is no built-in browser preview; files and changes are read in toron |  |
| `preview.refresh` | left out: no built-in browser preview |  |
| `preview.zoomIn` | left out: no built-in browser preview |  |
| `preview.zoomOut` | left out: no built-in browser preview |  |
| `preview.resetZoom` | left out: no built-in browser preview |  |
| `commandPalette.toggle` | `find` |  |
| `filePicker.toggle` | `files` |  |
| `projectSearch.toggle` | `seek` |  |
| `usage.open` | `usage` |  |
| `theme.select` | `colors` | t3code picks among installed themes; here you choose your seven colors or bring in a VS Code theme |
| `appearance.cycle` | `look` |  |
| `themeEditor.toggle` | `colors` | t3code has a visual theme editor; here the colors are edited by their words |
| `composer.stash` | `stash` |  |
| `composer.host` | left out: each project carries its own harness, model and machine; the harness rail in the model menu takes its place |  |
| `composer.cycleHost` | left out: no host to cycle; the harness rail steps instead |  |
| `composer.effort` | `effort` |  |
| `composer.increaseEffort` | `more` |  |
| `composer.decreaseEffort` | `less` |  |
| `composer.mode` | `plan` | t3code switches between asking and building; here `plan` asks for a plan before the work starts |
| `composer.workspace` | left out: agents work on one shared code in a project, with no worktree to choose |  |
| `composer.previousWorktree` | left out: no worktrees to step through |  |
| `composer.branch` | left out: no branch to pick for a run |  |
| `chat.new` | `new` |  |
| `chat.newLocal` | left out: there is no local-only run; all agents work on the project code |  |
| `chat.newWithoutProject` | left out: a thread without a project is left out (PARITY.md) |  |
| `chat.find` | `within` |  |
| `chat.citeSelection` | `quote` | t3code cites a selection from the editor; here you quote words marked in the thread |
| `editor.openFavorite` | `editor` |  |
| `modelPicker.toggle` | `model` |  |
| `modelPicker.previousProvider` | `mod+shift+ArrowUp` | t3code steps its provider list; here the same keys step the harness rail in the model menu, clear search and name the harness (app/keys.blood:179, app/liking_tests.blood:102) |
| `modelPicker.nextProvider` | `mod+shift+ArrowDown` | as above, the other way |
| `thread.stop` | `stop` |  |
| `thread.previous` | `prev` |  |
| `thread.next` | `next` |  |
| `thread.previousTurn` | `mine_up` | t3code steps through turns of the timeline; here it steps through your own messages |
| `thread.nextTurn` | `mine_down` | as above, forwards |
| `thread.toggleRead` | `unread` |  |
| `thread.settle` | `away` |  |
| `thread.pin` | `pin` |  |
| `thread.popout` | `window` |  |
| `thread.regenerateTitle` | left out: a thread is named by its first words, no model titles |  |
| `thread.undo` | `undo` |  |
| `usage.cost` | `cost` |  |
| `usage.tokens` | `tokens` |  |
| `usage.limits` | `limits` | t3code opens a limits view; here `l` in the finder goes to the usage page wherever you are, after `later` on a thread, and the limits stand there (app/limits.blood:62) |
| `usage.period.day` | `took_1` |  |
| `usage.period.week` | `took_7` |  |
| `usage.period.month` | `took_30` |  |
| `usage.period.quarter` | `took_90` |  |
| `view.reopenClosed` | left out: there is no closed tab; the recent list opens what you looked at last |  |
| `preview.focusUrl` | left out: no built-in browser preview |  |
| `preview.find` | left out: find on page belongs to the built-in browser preview, like the other preview rows |  |
