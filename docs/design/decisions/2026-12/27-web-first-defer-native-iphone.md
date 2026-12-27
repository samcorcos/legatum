# Ship web changes independently of iPhone releases

On 2026-12-27 the maintainer chose to iterate on the web and decide later which changes
to bring to iPhone ([#3379](https://github.com/samcorcos/legatum/issues/3379)). The installed
app may lag for weeks or months. Some web experiments will never need a native implementation.

This supersedes [automatic TestFlight builds](16-iphone-test-builds-cut-automatically.md).
Keep the [phone design principles](21-native-simplicity-mobile-first.md) while testing responsive
web views in the browser. Follow [Web first](../../../../CONTRIBUTING.md#web-first) for separate
tickets. A requested iPhone session can batch relevant work and [build manually](../../../ops/releasing.md#the-iphone-test-build-testflight).
Publishing to TestFlight needs a separate explicit choice.
