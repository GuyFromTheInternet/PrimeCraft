package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class ChunkVisibilityPacket extends Packet {
    public int x;
    public int z;
    public boolean visible;

    public ChunkVisibilityPacket() {
        this.shouldDelay = false;
    }

    public void read(DataInputStream dis) throws IOException {
        this.x = dis.readInt();
        this.z = dis.readInt();
        this.visible = dis.read() != 0;
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeInt(this.x);
        dos.writeInt(this.z);
        dos.write(this.visible ? 1 : 0);
    }

    public void handle(PacketListener listener) {
        listener.handleChunkVisibility(this);
    }

    public int getEstimatedSize() {
        return 9;
    }
}
