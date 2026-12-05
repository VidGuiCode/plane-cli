import type { ResolverCache } from "./resolver-cache.js";
export interface PlaneClientOptions {
    baseUrl: string;
    token: string;
    apiStyle: "issues" | "work-items";
    resolverCache?: ResolverCache;
    retries?: number;
    retryDelay?: number;
    apiVersion?: "v1" | "v2";
}
export declare class PlaneApiError extends Error {
    readonly status: number;
    readonly method?: string | undefined;
    readonly path?: string | undefined;
    readonly details?: unknown | undefined;
    constructor(status: number, message: string, method?: string | undefined, path?: string | undefined, details?: unknown | undefined);
}
export declare class PlaneApiRateLimitError extends PlaneApiError {
    readonly retryAfter: number | null;
    constructor(status: number, message: string, retryAfter: number | null, method?: string, path?: string, details?: unknown);
}
export declare class PlaneApiClient {
    private readonly options;
    private readonly maxRetries;
    private readonly baseDelay;
    constructor(options: PlaneClientOptions);
    forApiVersion(apiVersion: "v1" | "v2", retries?: number): PlaneApiClient;
    get baseUrl(): string;
    get token(): string;
    get resolverCache(): ResolverCache | undefined;
    resolveLookup<T, R>(path: string, select: (rows: T[]) => R | undefined): Promise<R | undefined>;
    issuesSegment(): string;
    private get headers();
    private url;
    private sleep;
    private calculateDelay;
    private isRetryableError;
    private fetchWithRetry;
    get<T>(path: string): Promise<T>;
    post<T>(path: string, body: unknown): Promise<T>;
    /**
     * POST that expects no response body — Plane answers `204 No Content` for
     * some action endpoints (e.g. page archive), which `post()` cannot parse.
     */
    postVoid(path: string, body?: unknown): Promise<void>;
    patch<T>(path: string, body: unknown): Promise<T>;
    delete(path: string): Promise<void>;
    put<T>(path: string, body: unknown): Promise<T>;
}
export type PlaneReadClient = Pick<PlaneApiClient, "get"> & Partial<Pick<PlaneApiClient, "resolveLookup">>;
export declare function cacheBatchReads(client: PlaneApiClient): PlaneReadClient;
export declare function findInResolverList<T, R>(client: PlaneReadClient, path: string, select: (rows: T[]) => R | undefined): Promise<R | undefined>;
export declare function fetchAll<T>(client: PlaneReadClient, path: string): Promise<T[]>;
export declare function unwrap<T>(res: T[] | {
    results: T[];
} | unknown): T[];
//# sourceMappingURL=api-client.d.ts.map