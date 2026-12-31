import test from 'node:test'
import assert from 'node:assert/strict'
import { tell_url } from '../app.js'
import { should_forget, still_pending } from '../like.js'

test('a press with words keeps its once, and a file named tell-me is not a press', () => {
  assert.equal(tell_url('p/1/tell?words=abc', '7'), 'p/1/tell?once=7&words=abc')
  assert.equal(tell_url('docs/tell-me.md', '7'), 'docs/tell-me.md')
})

test('the ok of a move comes before the news that turns the rows, so it does not forget the focus', () => {
  const pending = { label: 'Move up', to: 2 }
  // First the ok, then the redraw that turns the rows.
  assert.equal(should_forget(pending, true), false)
  assert.equal(still_pending(pending, pending), true)
  // A refusal forgets it; a timeout of this very pending move forgets it.
  assert.equal(should_forget(pending, false), true)
  assert.equal(still_pending(null, pending), false)
})
