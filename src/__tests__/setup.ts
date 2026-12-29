import "@testing-library/jest-dom";
import { beforeEach } from "vitest";
import "../i18n";

beforeEach(() => {
  window.localStorage.setItem("sweep.tutorialSeen.v2", "1");
});
