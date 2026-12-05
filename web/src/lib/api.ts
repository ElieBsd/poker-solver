import type { HandInput } from '#lib/types/HandInput.ts';
import type { HandView } from '#lib/types/HandView.ts';
import type { JobView } from '#lib/types/JobView.ts';
import type { NewJobs } from '#lib/types/NewJobs.ts';
import type { NewSession } from '#lib/types/NewSession.ts';
import type { PreflopNodeView } from '#lib/types/PreflopNodeView.ts';
import type { PushFoldSolution } from '#lib/types/PushFoldSolution.ts';
import type { SessionListItem } from '#lib/types/SessionListItem.ts';
import type { SessionPatch } from '#lib/types/SessionPatch.ts';
import type { SessionView } from '#lib/types/SessionView.ts';
import type { StatusView } from '#lib/types/StatusView.ts';

/** Réponse hors 2xx. `body` : JSON décodé (`{ error }` ou `{ diagnostics }`), sinon le texte brut, sinon null. */
export class ApiFailure extends Error {
	status: number;
	body: unknown;
	constructor(status: number, body: unknown) {
		super(failureMessage(status, body));
		this.name = 'ApiFailure';
		this.status = status;
		this.body = body;
	}
}

function failureMessage(status: number, body: unknown): string {
	if (body && typeof body === 'object' && 'error' in body && typeof body.error === 'string') {
		return body.error;
	}
	return `Erreur ${status}`;
}

async function request<T>(method: string, url: string, body?: unknown): Promise<T> {
	const init: RequestInit = { method };
	if (body !== undefined) {
		init.headers = { 'Content-Type': 'application/json' };
		init.body = JSON.stringify(body);
	}
	const res = await fetch(url, init);
	const text = await res.text();
	let data: unknown = null;
	if (text !== '') {
		try {
			data = JSON.parse(text);
		} catch {
			data = text;
		}
	}
	if (!res.ok) throw new ApiFailure(res.status, data);
	return data as T;
}

export const listSessions = () => request<SessionListItem[]>('GET', '/api/sessions');
export const createSession = (body: NewSession) => request<SessionView>('POST', '/api/sessions', body);
export const getSession = (id: number) => request<SessionView>('GET', `/api/sessions/${id}`);
export const patchSession = (id: number, body: SessionPatch) =>
	request<SessionView>('PATCH', `/api/sessions/${id}`, body);
export const saveHand = (sessionId: number, body: HandInput) =>
	request<HandView>('POST', `/api/sessions/${sessionId}/hands`, body);
export const getHand = (id: number) => request<HandView>('GET', `/api/hands/${id}`);
export const updateHand = (id: number, body: HandInput) =>
	request<HandView>('PUT', `/api/hands/${id}`, body);
export const deleteHand = (id: number) => request<void>('DELETE', `/api/hands/${id}`);
export const getPushFold = (stackBb: number, sbPost: number) =>
	request<PushFoldSolution>('GET', `/api/pushfold?stack_bb=${stackBb}&sb_post=${sbPost}`);
/** Nœud de la bibliothèque préflop (`tree_path` d'une décision) ; 404 s'il n'y est pas. */
export const getPreflopNode = (stackBb: number, sbPost: number, path: string) =>
	request<PreflopNodeView>(
		'GET',
		`/api/preflop/node?stack_bb=${stackBb}&sb_post=${sbPost}&path=${encodeURIComponent(path)}`
	);

// Page « État » (spec 1.2 § 10.3, § 11.2).
export const getStatus = () => request<StatusView>('GET', '/api/status');
/** Jobs créés ou remis en file ; liste vide : rien à faire. */
export const createJobs = (body: NewJobs) => request<JobView[]>('POST', '/api/jobs', body);
export const cancelJob = (id: number) => request<JobView>('POST', `/api/jobs/${id}/cancel`);
/** 202 sans corps. */
export const reanalyze = () => request<null>('POST', '/api/reanalyze');
