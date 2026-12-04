package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class ContainerClosePacket extends Packet {
    public int containerId;

    public ContainerClosePacket() {
    }

    public ContainerClosePacket(int containerId) {
        this.containerId = containerId;
    }

    public void handle(PacketListener listener) {
        listener.handleContainerClose(this);
    }

    public void read(DataInputStream dis) throws IOException {
        this.containerId = dis.readByte();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeByte(this.containerId);
    }

    public int getEstimatedSize() {
        return 1;
    }
}
