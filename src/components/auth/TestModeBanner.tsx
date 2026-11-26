import { TEST_MODE_NOTICE } from "../../lib/authView"

/** Deutlich sichtbarer Hinweis, solange das Backend den Testmodus meldet. */
function TestModeBanner() {
  return (
    <div className="test-mode-banner" role="alert">
      {TEST_MODE_NOTICE}
    </div>
  )
}

export default TestModeBanner
