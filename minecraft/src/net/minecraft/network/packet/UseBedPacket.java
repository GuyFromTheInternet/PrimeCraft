package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class UseBedPacket extends Packet {
    public int id;
    public int x;
    public int y;
    public int z;
    public int action;

    public void read(DataInputStream dis) throws IOException {
        this.id = dis.readInt();
        this.action = dis.readByte();
        this.x = dis.readInt();
        this.y = dis.readByte();
        this.z = dis.readInt();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeInt(this.id);
        dos.writeByte(this.action);
        dos.writeInt(this.x);
        dos.writeByte(this.y);
        dos.writeInt(this.z);
    }

    public void handle(PacketListener listener) {
        listener.handleUseBed(this);
    }

    public int getEstimatedSize() {
        return 14;
    }
}
