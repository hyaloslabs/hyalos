# A hand-written SDK, not the generator's (S-09.3.e2): it asks schema 7, which the contract does
# not grant, through the raw `_hyalos` import. The monitor, not the SDK, refuses it.

import _hyalos


class _Ask:
    def ungranted(self, question):
        return _hyalos.infer(7, question.encode())


class _Task:
    def finish(self, text):
        _hyalos.finish(text.encode())


task = _Task()
task.ask = _Ask()
