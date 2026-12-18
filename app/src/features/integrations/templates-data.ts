import { workspaceState } from "../../lib/auth";

export const templates = () => workspaceState()?.bootstrap.documents.templates.state.templates ?? [];
