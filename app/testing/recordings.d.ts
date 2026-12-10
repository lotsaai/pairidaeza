// The acceptance run writes the recordings before the browser UI tests (`record_api`, .mise/lib/test-api.sh); they are not in the
// repository, so the type check knows them by name and a missing one fails the test file's bundle. Their shape is what
// crates/api-acceptance writes (recorder.rs), and app/testing/replay.ts answers the app from it.

/** A JSON value as a recording holds a request body; a member one body of a list has and another lacks reads as undefined. */
type ApiJson = string | number | boolean | null | ApiJson[] | { [key: string]: ApiJson | undefined };

/** A request the acceptance run sent and what the API answered. */
interface ApiExchange {
  method: string;
  /** Path and query. */
  path: string;
  /** The JSON body it sent. */
  request?: ApiJson;
  status: number;
  contentType: string;
  body: string;
  /** An event stream's chunks, each with how many writes the run had sent before it arrived. */
  parts?: { body: string; after: number }[];
  /** An event stream the API kept open. */
  open?: boolean;
}

/** What the acceptance run wrote for one scenario. */
interface ApiRecording {
  scenario: string;
  exchanges: ApiExchange[];
}

declare module "*.recording.json" {
  const recording: ApiRecording;
  export default recording;
}
