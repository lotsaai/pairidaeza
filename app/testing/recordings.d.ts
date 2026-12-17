type ApiJson = string | number | boolean | null | ApiJson[] | { [key: string]: ApiJson | undefined };

interface ApiExchange {
  method: string;
  path: string;
  request?: ApiJson;
  status: number;
  contentType: string;
  body: string;
  parts?: { body: string; after: number }[];
  open?: boolean;
}

interface ApiRecording {
  scenario: string;
  exchanges: ApiExchange[];
}

declare module "*.recording.json" {
  const recording: ApiRecording;
  export default recording;
}
