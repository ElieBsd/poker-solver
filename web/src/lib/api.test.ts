import { afterEach, expect, test, vi } from 'vitest';
import { ApiFailure, createSession, deleteHand, getPreflopNode, listSessions } from './api';

afterEach(() => vi.unstubAllGlobals());

function stub(status: number, body: string) {
	const fetchMock = vi.fn(async () => new Response(status === 204 ? null : body, { status }));
	vi.stubGlobal('fetch', fetchMock);
	return fetchMock;
}

test('succès : JSON décodé', async () => {
	stub(200, '[{"id":1,"name":"a","created_at":"x","hand_count":0}]');
	expect((await listSessions())[0].id).toBe(1);
});

test('204 sans corps', async () => {
	stub(204, '');
	await expect(deleteHand(3)).resolves.toBeNull();
});

test('hors 2xx : ApiFailure avec statut et corps', async () => {
	const f = stub(422, '{"error":"Une session compte 2 ou 3 joueurs."}');
	const err = await createSession({
		name: 'x',
		players: ['a'],
		hero_index: 0,
		start_stack: 1,
		levels: [{ sb: 1, bb: 2 }]
	}).catch((e) => e);
	expect(err).toBeInstanceOf(ApiFailure);
	expect(err.status).toBe(422);
	expect(err.body).toEqual({ error: 'Une session compte 2 ou 3 joueurs.' });
	expect(err.message).toBe('Une session compte 2 ou 3 joueurs.');
	const [url, init] = f.mock.calls[0] as unknown as [string, RequestInit];
	expect(url).toBe('/api/sessions');
	expect(init.method).toBe('POST');
});

test('nœud préflop : chemin encodé, 404 en ApiFailure', async () => {
	const f = stub(404, '{"error":"Nœud absent de la bibliothèque."}');
	const err = await getPreflopNode(31.5, 0.5, 'limp/raise:3.5').catch((e) => e);
	expect(err).toBeInstanceOf(ApiFailure);
	expect(err.message).toBe('Nœud absent de la bibliothèque.');
	const [url] = f.mock.calls[0] as unknown as [string];
	expect(url).toBe('/api/preflop/node?stack_bb=31.5&sb_post=0.5&path=limp%2Fraise%3A3.5');
});
