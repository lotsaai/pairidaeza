// The browser globals the web build reads. NSH's environment has no DOM; on native targets these are absent.

/** The page's origin on the web; `undefined` on native targets. */
declare var origin: string | undefined;
/** The top-level browsing context on the web; `undefined` on native targets. */
declare var top: { location: { assign(url: string): void; readonly pathname: string; readonly search: string } } | undefined;
