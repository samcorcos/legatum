#!/usr/bin/env python3
"""Unit tests for credential and redirect boundaries in tools/art/generate-unit-clips.py."""
from __future__ import annotations

import importlib.util
import io
import os
import sys
import unittest
import urllib.error
import urllib.request
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))


def load_module():
    spec = importlib.util.spec_from_file_location(
        "generate_unit_clips", os.path.join(HERE, "generate-unit-clips.py")
    )
    mod = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    sys.modules["generate_unit_clips"] = mod
    spec.loader.exec_module(mod)
    return mod


M = load_module()


class _FakeResponse(io.BytesIO):
    def __enter__(self):
        return self

    def __exit__(self, exc_type, exc, tb):
        return False


class GenerateUnitClipsSecurityTests(unittest.TestCase):
    def test_redact_url_strips_query_fragment_and_userinfo(self):
        signed = "https://user:pass@media.example.com/bucket/clip.mp4?X-Goog-Signature=secret123#frag"
        redacted = M.redact_url(signed)
        self.assertEqual(redacted, "https://media.example.com/bucket/clip.mp4?<redacted>")
        self.assertNotIn("secret123", redacted)
        self.assertNotIn("pass", redacted)

    def test_api_request_rejects_unapproved_origin_and_redacts_url(self):
        with mock.patch.dict(os.environ, {"GEMINI_API_KEY": "test-secret-key"}):
            with self.assertRaises(ValueError) as ctx:
                M.api_request("GET", "https://evil.example/v1beta/interactions?token=abc")
        msg = str(ctx.exception)
        self.assertIn("https://evil.example/v1beta/interactions?<redacted>", msg)
        self.assertNotIn("abc", msg)

    def test_api_request_rejects_http_downgrade_and_non_standard_port(self):
        self.assertFalse(M.is_approved_api_url("http://generativelanguage.googleapis.com/v1beta/interactions"))
        self.assertFalse(M.is_approved_api_url("https://generativelanguage.googleapis.com:8443/v1beta/interactions"))
        self.assertTrue(M.is_approved_api_url("https://generativelanguage.googleapis.com/v1beta/interactions"))

    def test_redirect_handler_refuses_api_redirect_off_approved_host(self):
        handler = M._ValidatedRedirectHandler(require_approved_api=True)
        req = urllib.request.Request(
            "https://generativelanguage.googleapis.com/v1beta/interactions/123",
            headers={"x-goog-api-key": "test-secret-key"},
        )
        with self.assertRaises(urllib.error.HTTPError) as ctx:
            handler.redirect_request(req, None, 302, "Found", {}, "https://evil.example/steal?sig=secret")
        self.assertNotIn("secret", str(ctx.exception))

    def test_redirect_handler_strips_api_key_on_cross_origin_media_redirect(self):
        handler = M._ValidatedRedirectHandler(require_approved_api=False)
        req = urllib.request.Request(
            "https://generativelanguage.googleapis.com/v1beta/files/abc:download",
            headers={"x-goog-api-key": "test-secret-key"},
        )
        redirected = handler.redirect_request(
            req, None, 302, "Found", {}, "https://storage.googleapis.com/signed/clip.mp4?sig=xyz"
        )
        self.assertIsNotNone(redirected)
        assert redirected is not None
        lower_headers = {k.lower() for k in redirected.header_items()}
        self.assertNotIn("x-goog-api-key", lower_headers)

    def test_download_media_uses_credential_free_fetch_for_third_party_signed_url(self):
        seen_requests = []

        class _FakeOpener:
            def open(self, req, timeout=180):
                seen_requests.append(req)
                return _FakeResponse(b"mp4-bytes")

        with mock.patch.object(M, "_build_opener", return_value=_FakeOpener()):
            data = M.download_media("https://storage.googleapis.com/bucket/clip.mp4?sig=secret")

        self.assertEqual(data, b"mp4-bytes")
        self.assertEqual(len(seen_requests), 1)
        self.assertEqual(dict(seen_requests[0].header_items()), {})

    def test_download_media_never_retries_with_api_key_on_unapproved_host(self):
        seen_requests = []

        class _FakeOpener:
            def open(self, req, timeout=180):
                seen_requests.append(req)
                raise urllib.error.HTTPError(
                    req.full_url, 403, "Forbidden", {}, io.BytesIO(b"denied")
                )

        with mock.patch.dict(os.environ, {"GEMINI_API_KEY": "test-secret-key"}):
            with mock.patch.object(M, "_build_opener", return_value=_FakeOpener()):
                with self.assertRaises(RuntimeError) as ctx:
                    M.download_media("https://storage.googleapis.com/bucket/clip.mp4?sig=secret-token")

        self.assertEqual(len(seen_requests), 1)
        self.assertNotIn("secret-token", str(ctx.exception))
        self.assertIn("https://storage.googleapis.com/bucket/clip.mp4?<redacted>", str(ctx.exception))

    def test_download_media_retries_with_api_key_only_on_approved_api_host(self):
        seen_headers = []

        class _FakeOpener:
            def open(self, req, timeout=180):
                hdrs = {k.lower(): v for k, v in req.header_items()}
                seen_headers.append(hdrs)
                if "x-goog-api-key" not in hdrs:
                    raise urllib.error.HTTPError(req.full_url, 401, "Unauthorized", {}, io.BytesIO(b"auth required"))
                return _FakeResponse(b"approved-mp4")

        with mock.patch.dict(os.environ, {"GEMINI_API_KEY": "test-secret-key"}):
            with mock.patch.object(M, "_build_opener", return_value=_FakeOpener()):
                data = M.download_media("https://generativelanguage.googleapis.com/v1beta/files/123:download?alt=media")

        self.assertEqual(data, b"approved-mp4")
        self.assertEqual(len(seen_headers), 2)
        self.assertNotIn("x-goog-api-key", seen_headers[0])
        self.assertEqual(seen_headers[1].get("x-goog-api-key"), "test-secret-key")


if __name__ == "__main__":
    unittest.main()
