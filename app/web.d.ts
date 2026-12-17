// The browser globals the web build reads. NSH's environment has no DOM; on native targets these are absent.

declare var origin: string | undefined;
declare var top: { location: { assign(url: string): void; readonly pathname: string; readonly search: string } } | undefined;
