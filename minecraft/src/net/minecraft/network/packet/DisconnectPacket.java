package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class DisconnectPacket extends Packet {
    public String reason;

    public DisconnectPacket() {
    }

    public DisconnectPacket(String reason) {
        this.reason = reason;
    }

    public void read(DataInputStream dis) throws IOException {
        this.reason = readString(dis, 100);
    }

    public void write(DataOutputStream dos) throws IOException {
        writeString(this.reason, dos);
    }

    public void handle(PacketListener listener) {
        listener.handleDisconnect(this);
    }

    public int getEstimatedSize() {
        return this.reason.length();
    }
}
