package argo.saj;

import java.io.IOException;
import java.io.Reader;
import java.util.Arrays;

public final class SajParser {
    public void parse(Reader in, JsonListener jsonListener) throws InvalidSyntaxException, IOException {
        PositionTrackingPushbackReader pushbackReader = new PositionTrackingPushbackReader(in);
        char nextChar = (char)pushbackReader.read();
        switch (nextChar) {
            case '[':
                pushbackReader.unread(nextChar);
                jsonListener.startDocument();
                this.arrayString(pushbackReader, jsonListener);
                break;
            case '{':
                pushbackReader.unread(nextChar);
                jsonListener.startDocument();
                this.objectString(pushbackReader, jsonListener);
                break;
            default:
                throw new InvalidSyntaxException("Expected either [ or { but got [" + nextChar + "].", pushbackReader);
        }

        int trailingCharacter = this.readNextNonWhitespaceChar(pushbackReader);
        if (trailingCharacter != -1) {
            throw new InvalidSyntaxException("Got unexpected trailing character [" + (char)trailingCharacter + "].", pushbackReader);
        }

        jsonListener.endDocument();
    }

    private void arrayString(PositionTrackingPushbackReader pushbackReader, JsonListener jsonListener) throws InvalidSyntaxException, IOException {
        char firstChar = (char)this.readNextNonWhitespaceChar(pushbackReader);
        if (firstChar != '[') {
            throw new InvalidSyntaxException("Expected object to start with [ but got [" + firstChar + "].", pushbackReader);
        }

        jsonListener.startArray();
        char secondChar = (char)this.readNextNonWhitespaceChar(pushbackReader);
        pushbackReader.unread(secondChar);
        if (secondChar != ']') {
            this.aJsonValue(pushbackReader, jsonListener);
        }

        boolean gotEndOfArray = false;

        while (!gotEndOfArray) {
            char nextChar = (char)this.readNextNonWhitespaceChar(pushbackReader);
            switch (nextChar) {
                case ',':
                    this.aJsonValue(pushbackReader, jsonListener);
                    break;
                case ']':
                    gotEndOfArray = true;
                    break;
                default:
                    throw new InvalidSyntaxException("Expected either , or ] but got [" + nextChar + "].", pushbackReader);
            }
        }

        jsonListener.endArray();
    }

    private void objectString(PositionTrackingPushbackReader pushbackReader, JsonListener jsonListener) throws InvalidSyntaxException, IOException {
        char firstChar = (char)this.readNextNonWhitespaceChar(pushbackReader);
        if (firstChar != '{') {
            throw new InvalidSyntaxException("Expected object to start with { but got [" + firstChar + "].", pushbackReader);
        }

        jsonListener.startObject();
        char secondChar = (char)this.readNextNonWhitespaceChar(pushbackReader);
        pushbackReader.unread(secondChar);
        if (secondChar != '}') {
            this.aFieldToken(pushbackReader, jsonListener);
        }

        boolean gotEndOfObject = false;

        while (!gotEndOfObject) {
            char nextChar = (char)this.readNextNonWhitespaceChar(pushbackReader);
            switch (nextChar) {
                case ',':
                    this.aFieldToken(pushbackReader, jsonListener);
                    break;
                case '}':
                    gotEndOfObject = true;
                    break;
                default:
                    throw new InvalidSyntaxException("Expected either , or } but got [" + nextChar + "].", pushbackReader);
            }
        }

        jsonListener.endObject();
    }

    private void aFieldToken(PositionTrackingPushbackReader pushbackReader, JsonListener jsonListener) throws InvalidSyntaxException, IOException {
        char nextChar = (char)this.readNextNonWhitespaceChar(pushbackReader);
        if ('"' != nextChar) {
            throw new InvalidSyntaxException("Expected object identifier to begin with [\"] but got [" + nextChar + "].", pushbackReader);
        }

        pushbackReader.unread(nextChar);
        jsonListener.startField(this.stringToken(pushbackReader));
        char separatorChar = (char)this.readNextNonWhitespaceChar(pushbackReader);
        if (separatorChar != ':') {
            throw new InvalidSyntaxException("Expected object identifier to be followed by : but got [" + separatorChar + "].", pushbackReader);
        }

        this.aJsonValue(pushbackReader, jsonListener);
        jsonListener.endField();
    }

    private void aJsonValue(PositionTrackingPushbackReader pushbackReader, JsonListener jsonListener) throws InvalidSyntaxException, IOException {
        char nextChar = (char)this.readNextNonWhitespaceChar(pushbackReader);
        switch (nextChar) {
            case '"':
                pushbackReader.unread(nextChar);
                jsonListener.stringValue(this.stringToken(pushbackReader));
                break;
            case '-':
            case '0':
            case '1':
            case '2':
            case '3':
            case '4':
            case '5':
            case '6':
            case '7':
            case '8':
            case '9':
                pushbackReader.unread(nextChar);
                jsonListener.numberValue(this.numberToken(pushbackReader));
                break;
            case '[':
                pushbackReader.unread(nextChar);
                this.arrayString(pushbackReader, jsonListener);
                break;
            case 'f':
                char[] remainingFalseTokenCharacters = new char[4];
                int falseTokenCharactersRead = pushbackReader.read(remainingFalseTokenCharacters);
                if (falseTokenCharactersRead != 4
                    || remainingFalseTokenCharacters[0] != 'a'
                    || remainingFalseTokenCharacters[1] != 'l'
                    || remainingFalseTokenCharacters[2] != 's'
                    || remainingFalseTokenCharacters[3] != 'e') {
                    pushbackReader.uncount(remainingFalseTokenCharacters);
                    throw new InvalidSyntaxException(
                        "Expected 'f' to be followed by [[a, l, s, e]], but got [" + Arrays.toString(remainingFalseTokenCharacters) + "].", pushbackReader
                    );
                }

                jsonListener.falseValue();
                break;
            case 'n':
                char[] remainingNullTokenCharacters = new char[3];
                int nullTokenCharactersRead = pushbackReader.read(remainingNullTokenCharacters);
                if (nullTokenCharactersRead != 3
                    || remainingNullTokenCharacters[0] != 'u'
                    || remainingNullTokenCharacters[1] != 'l'
                    || remainingNullTokenCharacters[2] != 'l') {
                    pushbackReader.uncount(remainingNullTokenCharacters);
                    throw new InvalidSyntaxException(
                        "Expected 'n' to be followed by [[u, l, l]], but got [" + Arrays.toString(remainingNullTokenCharacters) + "].", pushbackReader
                    );
                }

                jsonListener.nullValue();
                break;
            case 't':
                char[] remainingTrueTokenCharacters = new char[3];
                int trueTokenCharactersRead = pushbackReader.read(remainingTrueTokenCharacters);
                if (trueTokenCharactersRead != 3
                    || remainingTrueTokenCharacters[0] != 'r'
                    || remainingTrueTokenCharacters[1] != 'u'
                    || remainingTrueTokenCharacters[2] != 'e') {
                    pushbackReader.uncount(remainingTrueTokenCharacters);
                    throw new InvalidSyntaxException(
                        "Expected 't' to be followed by [[r, u, e]], but got [" + Arrays.toString(remainingTrueTokenCharacters) + "].", pushbackReader
                    );
                }

                jsonListener.trueValue();
                break;
            case '{':
                pushbackReader.unread(nextChar);
                this.objectString(pushbackReader, jsonListener);
                break;
            default:
                throw new InvalidSyntaxException("Invalid character at start of value [" + nextChar + "].", pushbackReader);
        }
    }

    private String numberToken(PositionTrackingPushbackReader in) throws InvalidSyntaxException, IOException {
        StringBuilder result = new StringBuilder();
        char firstChar = (char)in.read();
        if ('-' == firstChar) {
            result.append('-');
        } else {
            in.unread(firstChar);
        }

        result.append(this.nonNegativeNumberToken(in));
        return result.toString();
    }

    private String nonNegativeNumberToken(PositionTrackingPushbackReader in) throws InvalidSyntaxException, IOException {
        StringBuilder result = new StringBuilder();
        char firstChar = (char)in.read();
        if ('0' == firstChar) {
            result.append('0');
            result.append(this.possibleFractionalComponent(in));
            result.append(this.possibleExponent(in));
        } else {
            in.unread(firstChar);
            result.append(this.nonZeroDigitToken(in));
            result.append(this.digitString(in));
            result.append(this.possibleFractionalComponent(in));
            result.append(this.possibleExponent(in));
        }

        return result.toString();
    }

    private char nonZeroDigitToken(PositionTrackingPushbackReader in) throws InvalidSyntaxException, IOException {
        char nextChar = (char)in.read();
        switch (nextChar) {
            case '1':
            case '2':
            case '3':
            case '4':
            case '5':
            case '6':
            case '7':
            case '8':
            case '9':
                return nextChar;
            default:
                throw new InvalidSyntaxException("Expected a digit 1 - 9 but got [" + nextChar + "].", in);
        }
    }

    private char digitToken(PositionTrackingPushbackReader in) throws InvalidSyntaxException, IOException {
        char nextChar = (char)in.read();
        switch (nextChar) {
            case '0':
            case '1':
            case '2':
            case '3':
            case '4':
            case '5':
            case '6':
            case '7':
            case '8':
            case '9':
                return nextChar;
            default:
                throw new InvalidSyntaxException("Expected a digit 1 - 9 but got [" + nextChar + "].", in);
        }
    }

    private String digitString(PositionTrackingPushbackReader in) throws IOException {
        StringBuilder result = new StringBuilder();
        boolean gotANonDigit = false;

        while (!gotANonDigit) {
            char nextChar = (char)in.read();
            switch (nextChar) {
                case '0':
                case '1':
                case '2':
                case '3':
                case '4':
                case '5':
                case '6':
                case '7':
                case '8':
                case '9':
                    result.append(nextChar);
                    break;
                default:
                    gotANonDigit = true;
                    in.unread(nextChar);
            }
        }

        return result.toString();
    }

    private String possibleFractionalComponent(PositionTrackingPushbackReader pushbackReader) throws InvalidSyntaxException, IOException {
        StringBuilder result = new StringBuilder();
        char firstChar = (char)pushbackReader.read();
        if (firstChar == '.') {
            result.append('.');
            result.append(this.digitToken(pushbackReader));
            result.append(this.digitString(pushbackReader));
        } else {
            pushbackReader.unread(firstChar);
        }

        return result.toString();
    }

    private String possibleExponent(PositionTrackingPushbackReader pushbackReader) throws InvalidSyntaxException, IOException {
        StringBuilder result = new StringBuilder();
        char firstChar = (char)pushbackReader.read();
        if (firstChar != '.' && firstChar != 'E') {
            pushbackReader.unread(firstChar);
        } else {
            result.append('E');
            result.append(this.possibleSign(pushbackReader));
            result.append(this.digitToken(pushbackReader));
            result.append(this.digitString(pushbackReader));
        }

        return result.toString();
    }

    private String possibleSign(PositionTrackingPushbackReader pushbackReader) throws IOException {
        StringBuilder result = new StringBuilder();
        char firstChar = (char)pushbackReader.read();
        if (firstChar != '+' && firstChar != '-') {
            pushbackReader.unread(firstChar);
        } else {
            result.append(firstChar);
        }

        return result.toString();
    }

    private String stringToken(PositionTrackingPushbackReader in) throws InvalidSyntaxException, IOException {
        StringBuilder result = new StringBuilder();
        char firstChar = (char)in.read();
        if ('"' != firstChar) {
            throw new InvalidSyntaxException("Expected [\"] but got [" + firstChar + "].", in);
        }

        boolean stringClosed = false;

        while (!stringClosed) {
            char nextChar = (char)in.read();
            switch (nextChar) {
                case '"':
                    stringClosed = true;
                    break;
                case '\\':
                    char escapedChar = this.escapedStringChar(in);
                    result.append(escapedChar);
                    break;
                default:
                    result.append(nextChar);
            }
        }

        return result.toString();
    }

    private char escapedStringChar(PositionTrackingPushbackReader in) throws InvalidSyntaxException, IOException {
        char firstChar = (char)in.read();
        char result;
        switch (firstChar) {
            case '"':
                result = '"';
                break;
            case '/':
                result = '/';
                break;
            case '\\':
                result = '\\';
                break;
            case 'b':
                result = '\b';
                break;
            case 'f':
                result = '\f';
                break;
            case 'n':
                result = '\n';
                break;
            case 'r':
                result = '\r';
                break;
            case 't':
                result = '\t';
                break;
            case 'u':
                result = (char)this.hexadecimalNumber(in);
                break;
            default:
                throw new InvalidSyntaxException("Unrecognised escape character [" + firstChar + "].", in);
        }

        return result;
    }

    private int hexadecimalNumber(PositionTrackingPushbackReader in) throws InvalidSyntaxException, IOException {
        char[] resultCharArray = new char[4];
        int readSize = in.read(resultCharArray);
        if (readSize != 4) {
            throw new InvalidSyntaxException(
                "Expected a 4 digit hexidecimal number but got only [" + readSize + "], namely [" + String.valueOf(resultCharArray, 0, readSize) + "].", in
            );
        }

        try {
            return Integer.parseInt(String.valueOf(resultCharArray), 16);
        } catch (NumberFormatException e) {
            in.uncount(resultCharArray);
            throw new InvalidSyntaxException("Unable to parse [" + String.valueOf(resultCharArray) + "] as a hexidecimal number.", e, in);
        }
    }

    private int readNextNonWhitespaceChar(PositionTrackingPushbackReader in) throws IOException {
        boolean gotNonWhitespace = false;

        int nextChar;
        do {
            nextChar = in.read();
            switch (nextChar) {
                case 9:
                case 10:
                case 13:
                case 32:
                    break;
                default:
                    gotNonWhitespace = true;
            }
        } while (!gotNonWhitespace);

        return nextChar;
    }
}
