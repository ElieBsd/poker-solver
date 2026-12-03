import { render, screen, waitFor } from '@testing-library/svelte';
import { beforeAll, beforeEach, expect, test, vi } from 'vitest';
import * as api from '#lib/api.ts';
import { parseLine } from '#lib/engine.ts';
import { ctxB, erase, loadEngine, press, type } from '#lib/test-utils.ts';
import type { HandView } from '#lib/types/HandView.ts';
import type { SessionView } from '#lib/types/SessionView.ts';
import Page from './+page.svelte';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));
vi.mock('#lib/api.ts', async (importOriginal) => ({
	...(await importOriginal<typeof import('#lib/api.ts')>()),
	getHand: vi.fn(),
	getSession: vi.fn(),
	saveHand: vi.fn(),
	updateHand: vi.fn(),
	patchSession: vi.fn()
}));

beforeAll(loadEngine);

// Session HU après la main B.
const session: SessionView = {
	id: 1,
	name: 'HU',
	created_at: '2026-12-03T17:00:00Z',
	ctx: { ...ctxB, stacks: [4000, 7600], default_button: 1 },
	stacks_estimated: [false, false],
	hands: [
		{
			id: 7,
			seq: 1,
			canonical: 's K9s a',
			is_draft: false,
			headline: { best: ['jam'], ev_loss_bb: 0, quality: 'ApproxModel' }
		}
	],
	hand_count: 1,
	flops_3way: 0
};

beforeEach(() => {
	vi.clearAllMocks();
	const hand: HandView = {
		id: 7,
		session_id: 1,
		seq: 1,
		created_at: '2026-12-03T17:01:00Z',
		notation: 's k9s a',
		canonical: 's K9s a',
		is_draft: false,
		record: parseLine(ctxB, 's k9s a').record,
		decisions: [],
		prev_id: null,
		next_id: null
	};
	vi.mocked(api.getHand).mockResolvedValue(hand);
	vi.mocked(api.getSession).mockResolvedValue(session);
	vi.mocked(api.saveHand).mockResolvedValue(hand);
	vi.mocked(api.updateHand).mockResolvedValue(hand);
});

async function recall() {
	const view = render(Page, { props: { data: { session } } });
	const input = screen.getByRole('textbox') as HTMLInputElement;
	await press(input, 'ArrowUp');
	await waitFor(() => expect(input.value).toBe('s k9s a'));
	expect(screen.getByText('Modification de la main 1')).toBeTruthy();
	return { view, input };
}

test('emptying the line leaves edit mode: the next hand is created, not overwritten', async () => {
	const { input } = await recall();
	await erase(input);
	await waitFor(() => expect(screen.queryByText('Modification de la main 1')).toBeNull());
	await type(input, 's qq a');
	await press(input, 'Enter');
	await waitFor(() => expect(api.saveHand).toHaveBeenCalledWith(1, { line: 's qq a', draft: false }));
	expect(api.updateHand).not.toHaveBeenCalled();
});

test('recalled hand is still updated when the line is edited without being emptied', async () => {
	const { input } = await recall();
	await type(input, ' ');
	await press(input, 'Enter');
	await waitFor(() => expect(api.updateHand).toHaveBeenCalledWith(7, { line: 's k9s a ', draft: false }));
	expect(api.saveHand).not.toHaveBeenCalled();
});

test('changing session resets the line, edit mode and help', async () => {
	const { view, input } = await recall();
	await press(input, '?');
	expect(screen.getByLabelText('Aide')).toBeTruthy();
	await view.rerender({ data: { session: { ...session, id: 2, name: 'Autre', hands: [] } } });
	await waitFor(() => expect(input.value).toBe(''));
	expect(screen.queryByText('Modification de la main 1')).toBeNull();
	expect(screen.queryByLabelText('Aide')).toBeNull();
});
