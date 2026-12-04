package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class TileUpdatePacket extends Packet {
    public int x;
    public int y;
    public int z;
    public int block;
    public int data;

    public TileUpdatePacket() {
        this.shouldDelay = true;
    }

    public void read(DataInputStream dis) throws IOException {
        this.x = dis.readInt();
        this.y = dis.read();
        this.z = dis.readInt();
        this.block = dis.read();
        this.data = dis.read();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeInt(this.x);
        dos.write(this.y);
        dos.writeInt(this.z);
        dos.write(this.block);
        dos.write(this.data);
    }

    public void handle(PacketListener listener) {
        listener.handleTileUpdate(this);
    }

    public int getEstimatedSize() {
        return 11;
    }
}
