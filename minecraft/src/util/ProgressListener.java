package util;

public interface ProgressListener {
    void progressStartNoAbort(String string);

    void progressStage(String status);

    void progressStagePercentage(int i);
}
