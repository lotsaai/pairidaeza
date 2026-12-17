import { host } from "nsh";
import { openOnboardingAt } from "../src/features/models";
import "../App";

host.on<string>("open-onboarding", (path) => openOnboardingAt(path));
