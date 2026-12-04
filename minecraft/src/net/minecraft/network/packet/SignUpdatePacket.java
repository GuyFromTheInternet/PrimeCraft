package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class SignUpdatePacket extends Packet {
    public int x;
    public int y;
    public int z;
    public String[] lines;

    public SignUpdatePacket() {
        this.shouldDelay = true;
    }

    public SignUpdatePacket(int x, int y, int z, String[] lines) {
        this.shouldDelay = true;
        this.x = x;
        this.y = y;
        this.z = z;
        this.lines = lines;
    }

    public void read(DataInputStream dis) throws IOException {
        this.x = dis.readInt();
        this.y = dis.readShort();
        this.z = dis.readInt();
        this.lines = new String[4];

        for (int i = 0; i < 4; i++) {
            this.lines[i] = readString(dis, 15);
        }
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeInt(this.x);
        dos.writeShort(this.y);
        dos.writeInt(this.z);

        for (int i = 0; i < 4; i++) {
            writeString(this.lines[i], dos);
        }
    }

    public void handle(PacketListener listener) {
        listener.handleSignUpdate(this);
    }

    public int getEstimatedSize() {
        int size = 0;

        for (int i = 0; i < 4; i++) {
            size += this.lines[i].length();
        }

        return size;
    }
}
