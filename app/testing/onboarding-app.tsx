// Test entries only. The app, with a way for a test to open the onboarding step's address, as the browser does from /onboarding and
// /onboarding/model.
import { host } from "nsh";
import { openOnboardingAt } from "../src/features/models";
import "../App";

host.on<string>("open-onboarding", (path) => openOnboardingAt(path));
