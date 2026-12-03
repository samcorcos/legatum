# The research screen's Age header outlived the screen it belonged to

When the research screen became the full-screen prerequisite tree, its Age header component (`EraObjectivesResearch`) stopped being rendered, but the component, its CSS, a unit test and one e2e test stayed behind. The unit test kept passing because it rendered the component directly, so nothing flagged it; the e2e test asserted a header the dialog no longer has. Two tour specs already asserted the header was absent.

Lesson: when a screen is replaced, search for components that only their own tests still import (an export with no non-test caller). A unit test that mounts a component directly does not prove any screen still shows it.
