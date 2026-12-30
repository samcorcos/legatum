"""tools/ops/ask-check.sh against a pretend site and Worker: a try must not repeat what the last one read."""
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent.parent / 'tools/ops/ask-check.sh'
# Each read of versions.json takes the next line of `site` ("down" fails it). The Worker takes only rules 184.
CURL = r'''#!/usr/bin/env bash
case "$*" in
  *versions.json*)
    line=$(head -1 site); tail -n +2 site > rest; mv rest site
    [ "$line" != down ] || exit 22
    echo "{\"builds\":[{\"rules\":$line}]}" ;;
  *)
    echo post >> posts
    if [[ "$*" == *'"rules":184'* ]]; then echo '{"answer":"Rest."}' > reply.json; printf 200
    else echo '{"error":"rules"}' > reply.json; printf 409; fi ;;
esac
'''
GH = '#!/usr/bin/env bash\necho "$1 $2" >> gh-calls\n'


class AskCheck(unittest.TestCase):
    def check(self, *site):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            for name, text in (('curl', CURL), ('gh', GH)):
                (folder / name).write_text(text)
                (folder / name).chmod(0o755)
            (folder / 'site').write_text('\n'.join(site) + '\n')
            env = {**os.environ, 'PATH': f"{tmp}:{os.environ['PATH']}", 'ASK_URL': 'https://ask.test', 'RUN': 'run', 'ASK_CHECK_WAIT': '0'}
            code = subprocess.run(['bash', SCRIPT], cwd=tmp, env=env, capture_output=True, timeout=30).returncode
            return code, (folder / 'posts').read_text().count('post'), 'issue create' in (folder / 'gh-calls').read_text()

    def test_a_deploy_between_the_read_and_the_question_is_no_outage(self):
        self.assertEqual(self.check('183', '184'), (0, 2, False))

    def test_one_failed_read_of_the_site_is_no_outage(self):
        self.assertEqual(self.check('down', '184'), (0, 2, False))

    def test_a_site_that_stays_down_opens_an_issue(self):
        self.assertEqual(self.check('down', 'down', 'down'), (1, 3, True))


if __name__ == '__main__':
    unittest.main()
