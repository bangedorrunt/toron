# The 81 commands of t3code, and what does them here

Kept from t3code's `COMMAND_LABELS`, `USAGE_COMMAND_LABELS` and `LATE_COMMAND_LABELS` in `apps/web/src/components/settings/KeybindingsSettings.logic.ts` (commit `1366d26f`). Their names are held in `beside/kept/commands.txt`, and this table is checked against them and against the command ids of `app/keys.blood` by the test named below.

| In t3code | Here |
| --- | --- |
| `workspace.focusNext` | `after` |
| `workspace.focusPrevious` | `before` |
| `composer.sendAlternate` | left out: while a turn runs toron sends as a queued message with the same Send press, so there is no alternate send command |
| `composer.sendBackground` | `send_stay` |
| `composer.sendAndNewThread` | `send_new` |
| `composer.sendAndNextThread` | `send_next` |
| `composer.dictation` | left out: dictation is the browser or operating system; toron reads answers aloud, it does not take speech in |
| `thread.steerQueuedMessage` | `first` |
| `thread.editQueuedMessage` | `reword` |
| `thread.copyReference` | `link` |
| `thread.recent.next` | `recent` |
| `thread.recent.previous` | `recent` |
| `sidebar.toggle` | `list` |
| `navigation.back` | `back` |
| `navigation.forward` | `forth` |
| `terminal.toggle` | left out: agents work in the panes of the harnesses, toron has no terminal of its own |
| `terminal.split` | left out: no built-in terminal |
| `terminal.splitVertical` | left out: no built-in terminal |
| `terminal.new` | left out: no built-in terminal |
| `terminal.close` | left out: no built-in terminal |
| `terminal.previous` | left out: no built-in terminal |
| `terminal.next` | left out: no built-in terminal |
| `rightPanel.toggle` | `panel` |
| `rightPanel.new` | left out: the panel holds crew, changes, files, mail and panes, none of them made anew |
| `threadPanel.toggle` | `panel` |
| `rightPanel.toggleMaximized` | `full` |
| `rightPanel.close` | `close` |
| `pullRequest.copyNumber` | left out: work lands on main itself, there are no pull requests |
| `diff.toggle` | `changes` |
| `preview.toggle` | left out: there is no built-in browser preview; files and changes are read in toron |
| `preview.refresh` | left out: no built-in browser preview |
| `preview.zoomIn` | left out: no built-in browser preview |
| `preview.zoomOut` | left out: no built-in browser preview |
| `preview.resetZoom` | left out: no built-in browser preview |
| `commandPalette.toggle` | `find` |
| `filePicker.toggle` | `files` |
| `projectSearch.toggle` | `seek` |
| `usage.open` | `usage` |
| `theme.select` | `colors` |
| `appearance.cycle` | `look` |
| `themeEditor.toggle` | `colors` |
| `composer.stash` | `stash` |
| `composer.host` | left out: each project carries its own harness, model and machine; no host is chosen in the field |
| `composer.cycleHost` | left out: no host to cycle |
| `composer.effort` | `effort` |
| `composer.increaseEffort` | `more` |
| `composer.decreaseEffort` | `less` |
| `composer.mode` | `plan` |
| `composer.workspace` | left out: agents work on one shared code in a project, with no worktree to choose |
| `composer.previousWorktree` | left out: no worktrees to step through |
| `composer.branch` | left out: no branch to pick for a run |
| `chat.new` | `new` |
| `chat.newLocal` | left out: there is no local-only run; all agents work on the project code |
| `chat.newWithoutProject` | left out: a thread without a project is left out (PARITY.md) |
| `chat.find` | `within` |
| `chat.citeSelection` | `quote` |
| `editor.openFavorite` | `editor` |
| `modelPicker.toggle` | `model` |
| `modelPicker.previousProvider` | left out: models are named with their harness, there is no provider list to step through |
| `modelPicker.nextProvider` | left out: no provider list to step through |
| `thread.stop` | `stop` |
| `thread.previous` | `prev` |
| `thread.next` | `next` |
| `thread.previousTurn` | `mine_up` |
| `thread.nextTurn` | `mine_down` |
| `thread.toggleRead` | `unread` |
| `thread.settle` | `away` |
| `thread.pin` | `pin` |
| `thread.popout` | `window` |
| `thread.regenerateTitle` | left out: a thread is named by its first words, no model titles |
| `thread.undo` | `undo` |
| `usage.cost` | `cost` |
| `usage.tokens` | `tokens` |
| `usage.limits` | `health` |
| `usage.period.day` | `took_1` |
| `usage.period.week` | `took_7` |
| `usage.period.month` | `took_30` |
| `usage.period.quarter` | `took_90` |
| `view.reopenClosed` | left out: there is no closed tab; the recent list opens what you looked at last |
| `preview.focusUrl` | left out: no built-in browser preview |
| `preview.find` | `seek` |
