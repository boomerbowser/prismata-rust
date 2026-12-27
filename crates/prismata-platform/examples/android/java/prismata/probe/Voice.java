package prismata.probe;

import android.media.AudioFormat;
import android.speech.tts.SynthesisCallback;
import android.speech.tts.SynthesisRequest;
import android.speech.tts.TextToSpeech;
import android.speech.tts.TextToSpeechService;
import android.util.Log;
import java.util.List;
import java.util.Locale;
import java.util.Set;

/** A voice that makes no sound, and writes down what TalkBack gives it to say. */
public final class Voice extends TextToSpeechService {
    @Override protected int onIsLanguageAvailable(String language, String country, String variant) { return TextToSpeech.LANG_COUNTRY_AVAILABLE; }
    @Override protected String[] onGetLanguage() { return new String[] {"eng", "USA", ""}; }
    @Override protected int onLoadLanguage(String language, String country, String variant) { return TextToSpeech.LANG_COUNTRY_AVAILABLE; }
    @Override protected void onStop() {}
    @Override public List<android.speech.tts.Voice> onGetVoices() {
        return List.of(new android.speech.tts.Voice("prismata", Locale.US, 400, 100, false, Set.of()));
    }
    @Override public String onGetDefaultVoiceNameFor(String language, String country, String variant) { return "prismata"; }
    @Override public int onIsValidVoiceName(String name) { return TextToSpeech.SUCCESS; }
    @Override public int onLoadVoice(String name) { return TextToSpeech.SUCCESS; }

    @Override protected void onSynthesizeText(SynthesisRequest request, SynthesisCallback to) {
        Log.i("prismata", "said " + request.getCharSequenceText());
        to.start(16000, AudioFormat.ENCODING_PCM_16BIT, 1);
        to.audioAvailable(new byte[640], 0, 640);
        to.done();
    }
}
