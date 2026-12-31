"""Orca's own words written down, a line each, as it would have spoken them: read by Orca as its customisations
(tools/ear/ear-linux.sh lays it in Orca's folder). No sound is made and no speech program is needed.

Each line of the file $EAR_SAYS names is the time, what kind it is and the words. A line of `--` says that Orca cut itself short."""
import os
import time

from orca import orca, speech, speechserver

OUT = open(os.environ["EAR_SAYS"], "a", buffering=1, encoding="utf-8")


def put(kind, words):
    OUT.write("%.2f\t%s\t%s\n" % (time.time(), kind, str(words).replace("\n", " / ")))


class Paper(speechserver.SpeechServer):
    """A voice that writes."""

    @staticmethod
    def getFactoryName():
        return "Paper"

    @staticmethod
    def getSpeechServers():
        return [Paper()]

    @staticmethod
    def getSpeechServer(info=None):
        return Paper()

    @staticmethod
    def shutdownActiveServers():
        pass

    def getInfo(self):
        return ["Paper", "paper"]

    def getVoiceFamilies(self):
        return []

    def speakCharacter(self, character, acss=None):
        put("letter", character)

    def speakKeyEvent(self, event, acss=None):
        put("key", getattr(event, "event_string", event))

    def speak(self, text=None, acss=None, interrupt=True):
        if text:
            put("says", text)

    def sayAll(self, utteranceIterator, progressCallback):
        for context, _ in utteranceIterator:
            put("reads", context.utterance)

    def stop(self):
        put("--", "")

    def __getattr__(self, name):
        return lambda *a, **k: None


paper = Paper()
speech.setSpeechServer(paper) if hasattr(speech, "setSpeechServer") else setattr(speech, "_speechserver", paper)
speech._speechserver = paper
speech.init = lambda *a, **k: setattr(speech, "_speechserver", paper)
put("began", "")
