package argo.saj;

import java.io.IOException;
import java.io.PushbackReader;
import java.io.Reader;

final class PositionTrackingPushbackReader implements ThingWithPosition {
    private final PushbackReader pushbackReader;
    private int characterCount = 0;
    private int lineCount = 1;
    private boolean lastCharacterWasCarriageReturn = false;

    public PositionTrackingPushbackReader(Reader in) {
        this.pushbackReader = new PushbackReader(in);
    }

    public void unread(char c) throws IOException {
        this.characterCount--;
        if (this.characterCount < 0) {
            this.characterCount = 0;
        }

        this.pushbackReader.unread(c);
    }

    public void uncount(char[] resultCharArray) {
        this.characterCount -= resultCharArray.length;
        if (this.characterCount < 0) {
            this.characterCount = 0;
        }
    }

    public int read() throws IOException {
        int result = this.pushbackReader.read();
        this.updateCharacterAndLineCounts(result);
        return result;
    }

    public int read(char[] buffer) throws IOException {
        int result = this.pushbackReader.read(buffer);

        for (char character : buffer) {
            this.updateCharacterAndLineCounts(character);
        }

        return result;
    }

    private void updateCharacterAndLineCounts(int result) {
        if (13 == result) {
            this.characterCount = 0;
            this.lineCount++;
            this.lastCharacterWasCarriageReturn = true;
        } else {
            if (10 == result && !this.lastCharacterWasCarriageReturn) {
                this.characterCount = 0;
                this.lineCount++;
            } else {
                this.characterCount++;
            }

            this.lastCharacterWasCarriageReturn = false;
        }
    }

    public int getColumn() {
        return this.characterCount;
    }

    public int getRow() {
        return this.lineCount;
    }
}
