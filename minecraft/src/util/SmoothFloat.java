package util;

public class SmoothFloat {
    private float targetValue;
    private float remainingValue;
    private float lastAmount;

    public float getNewDeltaValue(float deltaValue, float accelerationAmount) {
        this.targetValue += deltaValue;
        deltaValue = (this.targetValue - this.remainingValue) * accelerationAmount;
        this.lastAmount = this.lastAmount + (deltaValue - this.lastAmount) * 0.5F;
        if (deltaValue > 0.0F && deltaValue > this.lastAmount || deltaValue < 0.0F && deltaValue < this.lastAmount) {
            deltaValue = this.lastAmount;
        }

        this.remainingValue += deltaValue;
        return deltaValue;
    }
}
