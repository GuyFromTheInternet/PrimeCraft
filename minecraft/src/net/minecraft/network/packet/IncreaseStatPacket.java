package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class IncreaseStatPacket extends Packet {
    public int statId;
    public int amount;

    public void handle(PacketListener listener) {
        listener.handleIncreaseStat(this);
    }

    public void read(DataInputStream dis) throws IOException {
        this.statId = dis.readInt();
        this.amount = dis.readByte();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeInt(this.statId);
        dos.writeByte(this.amount);
    }

    public int getEstimatedSize() {
        return 6;
    }
}
