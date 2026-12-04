package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class LevelEventPacket extends Packet {
    public int eventId;
    public int data;
    public int x;
    public int y;
    public int z;

    public void read(DataInputStream dis) throws IOException {
        this.eventId = dis.readInt();
        this.x = dis.readInt();
        this.y = dis.readByte();
        this.z = dis.readInt();
        this.data = dis.readInt();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeInt(this.eventId);
        dos.writeInt(this.x);
        dos.writeByte(this.y);
        dos.writeInt(this.z);
        dos.writeInt(this.data);
    }

    public void handle(PacketListener listener) {
        listener.handleLevelEvent(this);
    }

    public int getEstimatedSize() {
        return 20;
    }
}
