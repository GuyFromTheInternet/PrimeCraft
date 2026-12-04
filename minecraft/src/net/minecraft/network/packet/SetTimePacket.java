package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class SetTimePacket extends Packet {
    public long time;

    public void read(DataInputStream dis) throws IOException {
        this.time = dis.readLong();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeLong(this.time);
    }

    public void handle(PacketListener listener) {
        listener.handleSetTime(this);
    }

    public int getEstimatedSize() {
        return 8;
    }
}
